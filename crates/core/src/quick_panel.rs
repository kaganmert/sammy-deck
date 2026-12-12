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

/// The Input a Monitor is showing, and the ones there are to choose from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    /// The Input the Monitor is showing.
    pub showing: String,
    /// The Inputs to choose from, the one showing included: every Input the
    /// Monitor has itself reported, once it has reported more than one. A
    /// Monitor does not list its Inputs, so until then there is nothing to
    /// choose from, and there may always be more than these.
    pub choices: Vec<String>,
}

/// What a card has for one Capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control<T> {
    /// Nothing: the Monitor does not have the Capability.
    Missing,
    /// A control that cannot be used: the Capability is Unavailable.
    Unavailable,
    /// A control at what the Monitor reported.
    At(T),
}

impl<T> Control<T> {
    /// The control for what `understood` makes of the value, which is
    /// Unavailable if that is nothing.
    fn understood_as<U>(self, understood: impl FnOnce(T) -> Option<U>) -> Control<U> {
        match self {
            Self::Missing => Control::Missing,
            Self::Unavailable => Control::Unavailable,
            Self::At(value) => understood(value).map_or(Control::Unavailable, Control::At),
        }
    }
}

/// What the card of a Monitor that is on has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controls {
    /// The Monitor's Brightness.
    pub brightness: Control<Level>,
    /// The Monitor's volume.
    pub volume: Control<Level>,
    /// Whether the Monitor's sound is muted.
    pub mute: Control<bool>,
    /// The Input the Monitor is showing.
    pub input: Control<Inputs>,
    /// What turns the Monitor off. It has no value to show: a Monitor with
    /// this card is on.
    pub power: Control<()>,
}

/// What a card shows of its Monitor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing yet: the Monitor is being asked for the first time.
    #[default]
    Asking,
    /// The Monitor is on.
    On(Controls),
    /// The Monitor is Off, and can be turned on.
    Off,
    /// The Monitor is Unreachable.
    Unreachable,
    /// The Monitor has ended the Pairing.
    PairingEnded,
    /// The Monitor could not be asked, for the reason given.
    Problem(String),
}

/// What the Quick Panel shows for one Monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// The Monitor's own identifier.
    pub monitor_id: String,
    /// The Monitor's own name.
    pub name: String,
    /// What is shown of the Monitor.
    pub state: State,
}

/// A range that has a slider on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    /// The Monitor's Brightness.
    Brightness,
    /// The Monitor's volume.
    Volume,
}

impl Slider {
    fn range(self) -> &'static Capability {
        match self {
            Self::Brightness => Capability::brightness(),
            Self::Volume => Capability::volume(),
        }
    }

    /// This slider's control among `controls`.
    fn control_in(self, controls: &mut Controls) -> &mut Control<Level> {
        match self {
            Self::Brightness => &mut controls.brightness,
            Self::Volume => &mut controls.volume,
        }
    }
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
    changing: tokio::sync::Mutex<()>,
    /// Counts the positions each slider was moved to. The highest is the latest.
    brightness_positions: AtomicU64,
    volume_positions: AtomicU64,
    shown: Mutex<Shown>,
}

impl Known {
    fn positions(&self, slider: Slider) -> &AtomicU64 {
        match slider {
            Slider::Brightness => &self.brightness_positions,
            Slider::Volume => &self.volume_positions,
        }
    }
}

#[derive(Default)]
struct Shown {
    state: State,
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

    /// Moves a range of a Monitor to where its slider was dragged, and tells
    /// what the Monitor answered.
    ///
    /// A slider is dragged through many positions faster than a Monitor
    /// answers. One change is on its way at a time, and a position that a
    /// later one has taken the place of by the time its turn comes is not sent
    /// at all: that is the `None`.
    pub async fn slide(
        &self,
        monitor_id: &str,
        slider: Slider,
        position: i64,
    ) -> Result<Option<Level>> {
        let range = slider.range();
        let known = self.known(monitor_id);
        let this = known.positions(slider).fetch_add(1, Ordering::SeqCst) + 1;
        let _changing = known.changing.lock().await;
        if known.positions(slider).load(Ordering::SeqCst) != this {
            return Ok(None);
        }
        let monitor = self.monitor(monitor_id)?;
        let answered = self
            .store
            .open(&monitor)?
            .change(range, &Change::To(Value::Number(position)))
            .await?;
        let answered = level(answered, range);
        let mut shown = lock(&known.shown);
        if let (State::On(controls), Some(level)) = (&mut shown.state, answered) {
            *slider.control_in(controls) = Control::At(level);
            shown.changes += 1;
        }
        Ok(answered)
    }

    /// Mutes a Monitor's sound, or lets it sound again, and tells what its
    /// card shows then.
    pub async fn mute(&self, monitor_id: &str, muted: bool) -> Result<Card> {
        self.change(monitor_id, Capability::mute(), Value::Switch(muted))
            .await
    }

    /// Turns a Monitor on, or off, and tells what its card shows then.
    ///
    /// A Monitor that was turned on may go on saying it is Off for a moment.
    /// Its card then stays as it is until the open panel asks again.
    pub async fn turn(&self, monitor_id: &str, on: bool) -> Result<Card> {
        self.change(monitor_id, Capability::power(), Value::Switch(on))
            .await
    }

    /// Makes a Monitor show another Input, and tells what its card shows then.
    /// The card offers the Inputs the Monitor has reported; one it has not is
    /// sent all the same, and it is the Monitor that refuses it.
    pub async fn show_input(&self, monitor_id: &str, input: &str) -> Result<Card> {
        self.change(
            monitor_id,
            Capability::input(),
            Value::Choice(input.to_owned()),
        )
        .await
    }

    /// Changes a Capability of a Monitor and asks the Monitor what its card
    /// shows then, since one change can bring others: a Monitor that was
    /// turned on has its controls again.
    async fn change(
        &self,
        monitor_id: &str,
        capability: &Capability,
        value: Value,
    ) -> Result<Card> {
        let known = self.known(monitor_id);
        let monitor = self.monitor(monitor_id)?;
        {
            let _changing = known.changing.lock().await;
            self.store
                .open(&monitor)?
                .change(capability, &Change::To(value))
                .await?;
            lock(&known.shown).changes += 1;
        }
        self.ask(&monitor).await;
        Ok(self.card_of(&monitor))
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
            .map(|monitor| self.card_of(monitor))
            .collect()
    }

    fn card_of(&self, monitor: &PairedMonitor) -> Card {
        Card {
            monitor_id: monitor.id.clone(),
            name: monitor.name.clone(),
            state: lock(&self.known(&monitor.id).shown).state.clone(),
        }
    }

    /// Asks a Monitor what its card shows and remembers what it said.
    async fn ask(&self, monitor: &PairedMonitor) {
        let known = self.known(&monitor.id);
        let changes_before = lock(&known.shown).changes;
        let state = match self.state_of(monitor).await {
            Ok(state) => state,
            Err(Error::Unreachable { .. }) => State::Unreachable,
            Err(Error::PairingRejected) => State::PairingEnded,
            Err(other) => State::Problem(other.to_string()),
        };
        let mut shown = lock(&known.shown);
        // What the Monitor answered to a change made here in the meantime is
        // newer than what it was read to be.
        if shown.changes == changes_before {
            shown.state = state;
        }
    }

    async fn state_of(&self, monitor: &PairedMonitor) -> Result<State> {
        let client = self.store.open(monitor)?;
        let power = control(client.read(Capability::power()).await)?;
        if power == Control::At(Value::Switch(false)) {
            return Ok(State::Off);
        }
        let brightness = Capability::brightness();
        let volume = Capability::volume();
        let input = Capability::input();
        Ok(State::On(Controls {
            brightness: control(client.read(brightness).await)?
                .understood_as(|value| level(value, brightness)),
            volume: control(client.read(volume).await)?.understood_as(|value| level(value, volume)),
            mute: control(client.read(Capability::mute()).await)?.understood_as(
                |value| match value {
                    Value::Switch(muted) => Some(muted),
                    _ => None,
                },
            ),
            input: {
                let showing = control(client.read(input).await)?;
                // Looked up after the reading, which is what makes an Input
                // known. If what was learned cannot be read, there is nothing
                // to choose from, and the card is none the worse.
                let reported = self
                    .store
                    .seen_values(&monitor.id, input)
                    .unwrap_or_default();
                showing.understood_as(|value| match value {
                    Value::Choice(showing) => Some(Inputs {
                        choices: if reported.len() > 1 && reported.contains(&showing) {
                            reported
                        } else {
                            Vec::new()
                        },
                        showing,
                    }),
                    _ => None,
                })
            },
            power: power.understood_as(|_| Some(())),
        }))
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

/// What a card has for a Capability that was read: a control, unless the
/// Monitor does not have the Capability.
fn control(read: Result<Reading>) -> Result<Control<Value>> {
    match read {
        Ok(Reading::Value(value)) => Ok(Control::At(value)),
        Ok(Reading::Unavailable | Reading::Unrecognized(_)) => Ok(Control::Unavailable),
        Err(Error::MissingCapability { .. }) => Ok(Control::Missing),
        Err(other) => Err(other),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `value` as a level of `range`, if it is one.
fn level(value: Value, range: &Capability) -> Option<Level> {
    match (value, range.kind) {
        (Value::Number(value), Kind::Range { min, max }) => Some(Level { value, min, max }),
        _ => None,
    }
}
