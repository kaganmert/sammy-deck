//! What the Deck shows and does about the Monitors themselves: the ones this
//! computer is paired with, the ones on the network, pairing and forgetting.
//!
//! The interface draws what comes out of here and decides nothing itself.

use std::time::Duration;

use crate::client::Address;
use crate::discovery::DiscoveredMonitor;
use crate::error::{Error, Result};
use crate::store::{PairedMonitor, PairingStore};

/// Something found on the network that answers as a Monitor does, as Add
/// Monitor lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The Monitor's own id.
    pub id: String,
    /// The name the Monitor goes by.
    pub name: String,
    /// The model code.
    pub model: String,
    /// Where it answered. Pairing with it starts here.
    pub address: Address,
    /// Whether this computer is paired with it already.
    pub paired: bool,
    /// Whether it is something SammyDeck has not been tried with: a Samsung TV
    /// answers the same way a Smart Monitor does.
    pub untested: bool,
}

impl From<DiscoveredMonitor> for Found {
    fn from(found: DiscoveredMonitor) -> Self {
        Self {
            untested: !found.info.is_smart_monitor(),
            id: found.info.id,
            name: found.info.name,
            model: found.info.model,
            address: found.address,
            paired: found.paired,
        }
    }
}

/// How an attempt at a Pairing ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingAttempt {
    /// The prompt was approved, and the Monitor is one of the paired ones now.
    Paired(PairedMonitor),
    /// Nobody approved the prompt on the Monitor in time, or somebody declined it.
    NotApproved,
    /// The Monitor is there, and IP Remote is turned off in its network settings.
    IpRemoteOff,
    /// Nothing answered at the address.
    NoAnswer,
    /// Something answered at the address, and not as a Samsung monitor does.
    NotAMonitor,
    /// What was typed is not an address, so nothing was asked of the network.
    NotAnAddress,
    /// Anything else, in words.
    Problem(String),
}

impl From<Result<PairedMonitor>> for PairingAttempt {
    fn from(outcome: Result<PairedMonitor>) -> Self {
        match outcome {
            Ok(monitor) => Self::Paired(monitor),
            Err(Error::PairingDenied) => Self::NotApproved,
            Err(Error::IpRemoteOff { .. }) => Self::IpRemoteOff,
            Err(Error::Unreachable { .. }) => Self::NoAnswer,
            Err(Error::NotAMonitor { .. }) => Self::NotAMonitor,
            Err(other) => Self::Problem(other.to_string()),
        }
    }
}

/// The Deck's side of the Pairings.
pub struct Deck {
    store: PairingStore,
    /// How long somebody has to approve the prompt on the Monitor.
    wait: Duration,
}

impl Deck {
    /// A Deck over the Pairings in `store` that gives somebody `wait` to approve
    /// a prompt.
    pub fn new(store: PairingStore, wait: Duration) -> Self {
        Self { store, wait }
    }

    /// The Monitors this computer is paired with, by name.
    pub fn monitors(&self) -> Result<Vec<PairedMonitor>> {
        self.store.monitors()
    }

    /// The Monitors that answer on the local network, by name.
    pub async fn find(&self) -> Result<Vec<Found>> {
        let found = self.store.discover().await?;
        Ok(found.into_iter().map(Found::from).collect())
    }

    /// Pairs with the Monitor at `address`, which shows a prompt that somebody
    /// approves with its remote. Pairing with a paired Monitor replaces the
    /// Pairing.
    pub async fn pair_with(&self, address: Address) -> PairingAttempt {
        self.store.pair(address, self.wait).await.into()
    }

    /// Pairs with the Monitor at an address somebody typed.
    pub async fn pair_at(&self, typed: &str) -> PairingAttempt {
        match Address::typed(typed) {
            Some(address) => self.pair_with(address).await,
            None => PairingAttempt::NotAnAddress,
        }
    }

    /// Pairs again with a paired Monitor, where it was last reached. For a
    /// Monitor that ended the Pairing: it need not be found on the network anew.
    pub async fn pair_again(&self, monitor_id: &str) -> PairingAttempt {
        let known = self.store.monitors().and_then(|monitors| {
            monitors
                .into_iter()
                .find(|monitor| monitor.id == monitor_id)
                .ok_or(Error::NotPaired)
        });
        match known {
            Ok(monitor) => self.pair_with(monitor.address).await,
            Err(problem) => Err(problem).into(),
        }
    }

    /// Forgets the Pairing with a Monitor: the Monitor, its access token and
    /// what was learned about it.
    pub fn forget(&self, monitor_id: &str) -> Result<()> {
        self.store.forget(monitor_id).map(|_| ())
    }
}
