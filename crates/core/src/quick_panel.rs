//! What the Quick Panel shows and does.
//!
//! The interface draws what this module hands it and passes on what the user
//! does; everything that decides something is here, where it can be tested
//! against a fake Monitor.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use tokio::sync::Notify;

use crate::capability::{Capability, Change, Kind, Reading, Value};
use crate::error::{Error, Result};
use crate::store::{PairedMonitor, PairingStore};

/// Where a range stands, with the two ends of its scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    /// The value, on the Monitor's own scale.
    pub value: i64,
    /// The lowest value of the scale.
    pub min: i64,
    /// The highest value of the scale.
    pub max: i64,
}

/// What the Quick Panel shows for one Monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// The Monitor's own identifier.
    pub monitor_id: String,
    /// The Monitor's own name.
    pub name: String,
    /// The Monitor's Brightness, or nothing if it did not say.
    pub brightness: Option<Level>,
}

/// The Quick Panel: one [`Card`] per paired Monitor.
pub struct QuickPanel {
    store: PairingStore,
    /// By Monitor id.
    lines: Mutex<HashMap<String, Arc<Line>>>,
    /// Counts the times the panel was opened or closed. An opening lasts for
    /// as long as this stays what it was when the opening began.
    openings: AtomicU64,
    /// Wakes an opening that is waiting for its next reading.
    opened_or_closed: Notify,
}

/// The order in which the panel talks to one Monitor.
#[derive(Default)]
struct Line {
    /// Held while a request to the Monitor is on its way, so there is one at a time.
    turn: tokio::sync::Mutex<()>,
    /// Counts the positions a slider was moved to. The highest is the latest.
    positions: AtomicU64,
}

impl QuickPanel {
    /// A panel for the Monitors paired in `store`.
    pub fn new(store: PairingStore) -> Self {
        Self {
            store,
            lines: Mutex::default(),
            openings: AtomicU64::new(0),
            opened_or_closed: Notify::new(),
        }
    }

    /// Shows the cards for as long as the panel is open: at once, and again
    /// `every` so often, since a value can be changed from elsewhere. Returns
    /// when the panel is closed or opened again.
    ///
    /// This is the only thing that asks a Monitor anything without the user
    /// doing something, so a panel that is not open asks nothing.
    pub async fn show_while_open(&self, every: Duration, mut show: impl FnMut(Result<Vec<Card>>)) {
        let opening = self.opened_or_closed_now();
        loop {
            let cards = self.cards().await;
            if self.openings.load(Ordering::SeqCst) != opening {
                return;
            }
            show(cards);
            tokio::select! {
                () = tokio::time::sleep(every) => {}
                () = self.opened_or_closed.notified() => {}
            }
            if self.openings.load(Ordering::SeqCst) != opening {
                return;
            }
        }
    }

    /// Closes the panel, which ends [`QuickPanel::show_while_open`].
    pub fn close(&self) {
        self.opened_or_closed_now();
    }

    /// Ends the opening there is, if any, and tells which one begins.
    fn opened_or_closed_now(&self) -> u64 {
        let now = self.openings.fetch_add(1, Ordering::SeqCst) + 1;
        self.opened_or_closed.notify_waiters();
        now
    }

    /// Moves a Monitor's Brightness to where its slider was dragged, and tells
    /// what the Monitor answered.
    ///
    /// A slider is dragged through many positions faster than a Monitor
    /// answers. One request is on its way at a time, and a position that a
    /// later one has taken the place of by the time its turn comes is not sent
    /// at all: that is the `None`.
    pub async fn slide_brightness(&self, monitor_id: &str, position: i64) -> Result<Option<Level>> {
        let range = Capability::brightness();
        let line = self.line(monitor_id);
        let mine = line.positions.fetch_add(1, Ordering::SeqCst) + 1;
        let _turn = line.turn.lock().await;
        if line.positions.load(Ordering::SeqCst) != mine {
            return Ok(None);
        }
        let monitor = self.monitor(monitor_id)?;
        let answered = self
            .store
            .open(&monitor)?
            .change(range, &Change::To(Value::Number(position)))
            .await?;
        Ok(level(&answered, range))
    }

    fn line(&self, monitor_id: &str) -> Arc<Line> {
        self.lines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(monitor_id.to_owned())
            .or_default()
            .clone()
    }

    fn monitor(&self, monitor_id: &str) -> Result<PairedMonitor> {
        self.store
            .monitors()?
            .into_iter()
            .find(|monitor| monitor.id == monitor_id)
            .ok_or(Error::NotPaired)
    }

    /// Asks every paired Monitor what its card shows. The cards are in the
    /// order of the Monitors' names.
    pub async fn cards(&self) -> Result<Vec<Card>> {
        let monitors = self.store.monitors()?;
        Ok(join_all(monitors.iter().map(|monitor| self.card(monitor))).await)
    }

    async fn card(&self, monitor: &PairedMonitor) -> Card {
        Card {
            monitor_id: monitor.id.clone(),
            name: monitor.name.clone(),
            brightness: self
                .level(monitor, Capability::brightness())
                .await
                .unwrap_or_default(),
        }
    }

    /// Where a range of a Monitor stands, or nothing if the Monitor has it and
    /// does not say.
    async fn level(&self, monitor: &PairedMonitor, range: &Capability) -> Result<Option<Level>> {
        Ok(match self.store.open(monitor)?.read(range).await? {
            Reading::Value(value) => level(&value, range),
            Reading::Unavailable | Reading::Unrecognized(_) => None,
        })
    }
}

/// `value` as a level of `range`, if it is one.
fn level(value: &Value, range: &Capability) -> Option<Level> {
    match (value, range.kind) {
        (Value::Number(value), Kind::Range { min, max }) => Some(Level {
            value: *value,
            min,
            max,
        }),
        _ => None,
    }
}
