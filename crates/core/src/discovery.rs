//! Finding Monitors on the local network.
//!
//! Every Samsung smart monitor and TV announces itself over mDNS. The
//! announcement says where the device is; the device itself is then asked who
//! it is, over the endpoint that answers without a Pairing. A device that
//! announces itself but does not answer is left out.

use std::collections::HashSet;
use std::time::Duration;

use mdns_sd::{Receiver, ResolvedService, ServiceDaemon, ServiceEvent};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until};

use crate::client::{Address, MonitorClient};
use crate::device_info::MonitorInfo;
use crate::error::{Error, Result};

/// The service a Monitor announces. Its port is that of the device-info endpoint.
const SERVICE_TYPE: &str = "_samsungmsf._tcp.local.";
/// A fake Monitor serves IP Control on whatever port is free and says which in
/// this entry of its announcement. A real Monitor has no such entry and always
/// uses the standard port.
const IP_CONTROL_PORT_ENTRY: &str = "ipControlPort";
/// The port mDNS is spoken on.
const MDNS_PORT: u16 = 5353;
/// Makes SammyDeck look for Monitors on another mDNS port than the standard
/// one. Real Monitors only answer on the standard port; this is for tests and
/// development against fake ones, which can announce themselves on a port of
/// their own to stay apart from the real network.
pub const MDNS_PORT_VARIABLE: &str = "SAMMY_DECK_MDNS_PORT";
/// A Monitor on the same network answers within a few hundred milliseconds.
const DEFAULT_WAIT: Duration = Duration::from_millis(1500);

/// A Monitor found on the local network. Finding one takes no Pairing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredMonitor {
    /// Who the Monitor says it is.
    pub info: MonitorInfo,
    /// Where it answered.
    pub address: Address,
}

/// Looks for Monitors on the local network.
#[derive(Clone, Debug)]
pub struct Discovery {
    mdns_port: u16,
    wait: Duration,
}

impl Default for Discovery {
    fn default() -> Self {
        Self::new()
    }
}

impl Discovery {
    /// A search of the local network that listens for a moment before it reports.
    pub fn new() -> Self {
        Self {
            mdns_port: MDNS_PORT,
            wait: DEFAULT_WAIT,
        }
    }

    /// A search of the local network, honouring [`MDNS_PORT_VARIABLE`].
    pub fn from_environment() -> Self {
        let port = std::env::var(MDNS_PORT_VARIABLE)
            .ok()
            .and_then(|port| port.parse().ok());
        match port {
            Some(port) => Self::new().mdns_port(port),
            None => Self::new(),
        }
    }

    /// Searches on another port than the standard one. Real Monitors only answer
    /// on the standard port; this is for fake ones.
    pub fn mdns_port(mut self, port: u16) -> Self {
        self.mdns_port = port;
        self
    }

    /// Every Monitor that answers, by name.
    pub async fn monitors(&self) -> Result<Vec<DiscoveredMonitor>> {
        let mut found = self.search(None).await?;
        found.sort_by(|a, b| {
            (a.info.name.as_str(), a.info.id.as_str())
                .cmp(&(b.info.name.as_str(), b.info.id.as_str()))
        });
        Ok(found)
    }

    /// The Monitor with this id, if it answers. Returns as soon as it does.
    pub async fn find(&self, id: &str) -> Result<Option<DiscoveredMonitor>> {
        let found = self.search(Some(id)).await?;
        Ok(found.into_iter().find(|monitor| monitor.info.id == id))
    }

    /// Listens for announcements and asks each announcer who it is. Stops early
    /// once the Monitor with the `wanted` id has answered.
    async fn search(&self, wanted: Option<&str>) -> Result<Vec<DiscoveredMonitor>> {
        let browse = Browse::start(self.mdns_port)?;
        let deadline = Instant::now() + self.wait;
        let mut listening = true;
        let mut asked: HashSet<Address> = HashSet::new();
        let mut answers = JoinSet::new();
        let mut found: Vec<DiscoveredMonitor> = Vec::new();

        // Announcers that were heard in time are given the time to answer.
        while listening || !answers.is_empty() {
            tokio::select! {
                event = browse.events.recv_async(), if listening => match event {
                    Ok(ServiceEvent::ServiceResolved(service)) => {
                        for address in addresses_in(&service) {
                            if asked.insert(address.clone()) {
                                answers.spawn(identify(address));
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(_) => listening = false,
                },
                () = sleep_until(deadline), if listening => listening = false,
                Some(answer) = answers.join_next(), if !answers.is_empty() => {
                    let Ok(Some(monitor)) = answer else { continue };
                    // A Monitor with several addresses answers once per address.
                    if found.iter().any(|known| known.info.id == monitor.info.id) {
                        continue;
                    }
                    let is_wanted = wanted == Some(monitor.info.id.as_str());
                    found.push(monitor);
                    if is_wanted {
                        break;
                    }
                }
                else => break,
            }
        }
        Ok(found)
    }
}

/// A running mDNS search, stopped when dropped.
struct Browse {
    daemon: ServiceDaemon,
    events: Receiver<ServiceEvent>,
}

impl Browse {
    fn start(mdns_port: u16) -> Result<Self> {
        let daemon = ServiceDaemon::new_with_port(mdns_port).map_err(discovery_error)?;
        let events = daemon.browse(SERVICE_TYPE).map_err(discovery_error)?;
        Ok(Self { daemon, events })
    }
}

impl Drop for Browse {
    fn drop(&mut self) {
        // Nothing useful can be done if the search refuses to stop.
        let _ = self.daemon.shutdown();
    }
}

fn discovery_error(error: mdns_sd::Error) -> Error {
    Error::Discovery(error.to_string())
}

/// Where an announcement says its device is. IPv4 only: that is what a Monitor
/// announces its endpoints on.
fn addresses_in(service: &ResolvedService) -> Vec<Address> {
    let ip_control_port = service
        .get_property_val_str(IP_CONTROL_PORT_ENTRY)
        .and_then(|port| port.parse().ok())
        .unwrap_or(Address::IP_CONTROL_PORT);
    let mut hosts: Vec<_> = service.get_addresses_v4().into_iter().collect();
    hosts.sort();
    hosts
        .into_iter()
        .map(|host| Address {
            host: host.to_string(),
            ip_control_port,
            device_info_port: service.get_port(),
        })
        .collect()
}

/// Asks whatever is at `address` who it is. Anything that does not answer like
/// a Monitor is not one.
async fn identify(address: Address) -> Option<DiscoveredMonitor> {
    let info = MonitorClient::new(address.clone(), None)
        .ok()?
        .info()
        .await
        .ok()?;
    Some(DiscoveredMonitor { info, address })
}
