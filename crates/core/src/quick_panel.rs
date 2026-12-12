//! What the Quick Panel shows and does.
//!
//! The interface draws what this module hands it and passes on what the user
//! does; everything that decides something is here, where it can be tested
//! against a fake Monitor.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::future::join_all;
use futures_util::stream::FuturesUnordered;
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
    /// Whether the Monitor is being asked for the first time, so that nothing
    /// is known of it yet.
    pub asking: bool,
}

/// One time the panel was opened. See [`QuickPanel::open`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opening(u64);

/// The Quick Panel: one [`Card`] per paired Monitor.
pub struct QuickPanel {
    store: PairingStore,
    /// By Monitor id.
    known: Mutex<HashMap<String, Arc<Known>>>,
    /// Counts the times the panel was opened or closed. An opening lasts for
    /// as long as this stays what it was when the opening began.
    openings: AtomicU64,
    /// Wakes the opening that is being shown.
    opened_or_closed: Notify,
}

/// What the panel knows of one Monitor, and the order in which it changes it.
#[derive(Default)]
struct Known {
    /// Held while a change is on its way to the Monitor, so there is one at a time.
    turn: tokio::sync::Mutex<()>,
    /// Counts the positions the slider was moved to. The highest is the latest.
    positions: AtomicU64,
    brightness: Mutex<KnownBrightness>,
}

#[derive(Clone, Copy, Default)]
struct KnownBrightness {
    /// Where it stands, or nothing if the Monitor did not say when last asked.
    level: Option<Level>,
    /// Whether the Monitor has answered, or failed to, at least once.
    asked: bool,
    /// Counts the changes made from the panel that the Monitor answered.
    changes: u64,
}

impl QuickPanel {
    /// A panel for the Monitors paired in `store`.
    pub fn new(store: PairingStore) -> Self {
        Self {
            store,
            known: Mutex::default(),
            openings: AtomicU64::new(0),
            opened_or_closed: Notify::new(),
        }
    }

    /// Opens the panel. The opening lasts until the panel is closed or opened
    /// again, and [`QuickPanel::show_while_open`] shows the cards for as long.
    pub fn open(&self) -> Opening {
        Opening(self.end_the_opening())
    }

    /// Closes the panel, which ends [`QuickPanel::show_while_open`].
    pub fn close(&self) {
        self.end_the_opening();
    }

    /// Ends the opening there is, if any, and tells which one would come next.
    fn end_the_opening(&self) -> u64 {
        let next = self.openings.fetch_add(1, Ordering::SeqCst) + 1;
        self.opened_or_closed.notify_waiters();
        next
    }

    /// Shows the cards for as long as `opening` lasts: at once what is known
    /// already, then each Monitor's card as it answers, and again `every` so
    /// often, since a value can be changed from elsewhere. Returns when the
    /// panel is closed or opened again, which may be before anything is shown.
    ///
    /// This is the only thing that asks a Monitor anything without the user
    /// doing something, so a panel that is not open asks nothing.
    pub async fn show_while_open(
        &self,
        opening: Opening,
        every: Duration,
        mut show: impl FnMut(Result<Vec<Card>>),
    ) {
        // Waits from here on, so nothing is missed between the check and the wait.
        let ended = self.opened_or_closed.notified();
        tokio::pin!(ended);
        if self.openings.load(Ordering::SeqCst) != opening.0 {
            return;
        }
        tokio::select! {
            () = &mut ended => {}
            () = self.keep_showing(every, &mut show) => {}
        }
    }

    async fn keep_showing(&self, every: Duration, show: &mut impl FnMut(Result<Vec<Card>>)) {
        loop {
            match self.store.monitors() {
                Err(error) => show(Err(error)),
                Ok(monitors) => {
                    show(Ok(self.cards_of(&monitors)));
                    // A Monitor that is slow to answer, or does not, holds
                    // back nobody's card but its own.
                    let mut asked: FuturesUnordered<_> =
                        monitors.iter().map(|monitor| self.ask(monitor)).collect();
                    while asked.next().await.is_some() {
                        show(Ok(self.cards_of(&monitors)));
                    }
                }
            }
            tokio::time::sleep(every).await;
        }
    }

    /// Moves a Monitor's Brightness to where its slider was dragged, and tells
    /// what the Monitor answered.
    ///
    /// A slider is dragged through many positions faster than a Monitor
    /// answers. One change is on its way at a time, and a position that a
    /// later one has taken the place of by the time its turn comes is not sent
    /// at all: that is the `None`.
    pub async fn slide_brightness(&self, monitor_id: &str, position: i64) -> Result<Option<Level>> {
        let range = Capability::brightness();
        let known = self.known(monitor_id);
        let this = known.positions.fetch_add(1, Ordering::SeqCst) + 1;
        let _turn = known.turn.lock().await;
        if known.positions.load(Ordering::SeqCst) != this {
            return Ok(None);
        }
        let monitor = self.monitor(monitor_id)?;
        let answered = self
            .store
            .open(&monitor)?
            .change(range, &Change::To(Value::Number(position)))
            .await?;
        let answered = level(&answered, range);
        let mut brightness = lock(&known.brightness);
        brightness.level = answered;
        brightness.asked = true;
        brightness.changes += 1;
        Ok(answered)
    }

    /// Asks every paired Monitor what its card shows, and waits for them all.
    /// The cards are in the order of the Monitors' names.
    pub async fn cards(&self) -> Result<Vec<Card>> {
        let monitors = self.store.monitors()?;
        join_all(monitors.iter().map(|monitor| self.ask(monitor))).await;
        Ok(self.cards_of(&monitors))
    }

    /// The cards of `monitors` as far as they are known, without asking.
    fn cards_of(&self, monitors: &[PairedMonitor]) -> Vec<Card> {
        monitors
            .iter()
            .map(|monitor| {
                let brightness = *lock(&self.known(&monitor.id).brightness);
                Card {
                    monitor_id: monitor.id.clone(),
                    name: monitor.name.clone(),
                    brightness: brightness.level,
                    asking: !brightness.asked,
                }
            })
            .collect()
    }

    /// Asks a Monitor where its Brightness stands and remembers what it said.
    async fn ask(&self, monitor: &PairedMonitor) {
        let known = self.known(&monitor.id);
        let changes_before = lock(&known.brightness).changes;
        // A Monitor that cannot be asked shows no Brightness, like one that
        // has none to tell.
        let answered = self.brightness_of(monitor).await.unwrap_or_default();
        let mut brightness = lock(&known.brightness);
        brightness.asked = true;
        // What the Monitor answered to a change made here in the meantime is
        // newer than what it was read to be.
        if brightness.changes == changes_before {
            brightness.level = answered;
        }
    }

    async fn brightness_of(&self, monitor: &PairedMonitor) -> Result<Option<Level>> {
        let range = Capability::brightness();
        Ok(match self.store.open(monitor)?.read(range).await? {
            Reading::Value(value) => level(&value, range),
            Reading::Unavailable | Reading::Unrecognized(_) => None,
        })
    }

    fn known(&self, monitor_id: &str) -> Arc<Known> {
        lock(&self.known)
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
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
