//! Finding Monitors on the local network.
//!
//! Every Samsung smart monitor and TV announces itself over mDNS. An
//! announcement only says where its sender is. Who the sender is comes from the
//! sender itself, over the endpoint that answers without a Pairing. A sender that
//! announces itself but does not answer there is left out.

use std::collections::HashSet;
use std::net::Ipv4Addr;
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
/// How long a search listens for announcements. A Monitor on the same network
/// answers within a few hundred milliseconds.
const LISTENING_TIME: Duration = Duration::from_millis(1500);

/// Makes SammyDeck look for Monitors on another mDNS port than the standard
/// one. Real Monitors only answer on the standard port; this is for tests and
/// development against fake ones, which can announce themselves on a port of
/// their own to stay apart from the real network.
pub const MDNS_PORT_VARIABLE: &str = "SAMMY_DECK_MDNS_PORT";

/// A Monitor found on the local network. Finding one takes no Pairing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredMonitor {
    /// Who the Monitor says it is.
    pub info: MonitorInfo,
    /// Where it answered.
    pub address: Address,
    /// Whether this computer holds a Pairing with it.
    pub paired: bool,
}

/// How SammyDeck looks for Monitors on the local network. The search itself is
/// run through a [`PairingStore`](crate::PairingStore).
#[derive(Clone, Debug)]
pub struct Discovery {
    mdns_port: u16,
}

impl Default for Discovery {
    fn default() -> Self {
        Self::new()
    }
}

/// Something that announced itself and answered like a Monitor when asked.
#[derive(Debug)]
pub(crate) struct Located {
    pub(crate) info: MonitorInfo,
    pub(crate) address: Address,
}

impl Discovery {
    /// A search of the local network the way real Monitors are found.
    pub fn new() -> Self {
        Self {
            mdns_port: MDNS_PORT,
        }
    }

    /// A search of the local network, honouring [`MDNS_PORT_VARIABLE`].
    pub fn from_environment() -> Result<Self> {
        let Some(port) = std::env::var_os(MDNS_PORT_VARIABLE) else {
            return Ok(Self::new());
        };
        // Falling back to the standard port would search the real network when
        // somebody meant to stay off it.
        let port = port.to_string_lossy();
        let port = port.parse().map_err(|_| {
            Error::Discovery(format!(
                "{MDNS_PORT_VARIABLE} is set to \"{port}\", which is not a port number"
            ))
        })?;
        Ok(Self::new().mdns_port(port))
    }

    /// Searches on another port than the standard one. Real Monitors only answer
    /// on the standard port; this is for fake ones.
    pub fn mdns_port(mut self, port: u16) -> Self {
        self.mdns_port = port;
        self
    }

    /// Everything that answers like a Monitor, by name.
    pub(crate) async fn monitors(&self) -> Result<Vec<Located>> {
        let mut found = self.search(None).await?;
        found.sort_by(|a, b| {
            (a.info.name.as_str(), a.info.id.as_str())
                .cmp(&(b.info.name.as_str(), b.info.id.as_str()))
        });
        Ok(found)
    }

    /// Whatever answers to this id, if anything does. Returns as soon as it does.
    ///
    /// The id is the answerer's own claim. Only the certificate it presents on
    /// IP Control shows whether it is the Monitor that was paired.
    pub(crate) async fn find(&self, id: &str) -> Result<Option<Located>> {
        let found = self.search(Some(id)).await?;
        Ok(found.into_iter().find(|located| located.info.id == id))
    }

    /// Listens for announcements and asks each announcer who it is. Stops early
    /// once the one with the `wanted` id has answered.
    async fn search(&self, wanted: Option<&str>) -> Result<Vec<Located>> {
        let browse = Browse::start(self.mdns_port)?;
        let deadline = Instant::now() + LISTENING_TIME;
        let mut listening = true;
        let mut asked: HashSet<Address> = HashSet::new();
        let mut answers = JoinSet::new();
        let mut found: Vec<Located> = Vec::new();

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
                    let located = match answer {
                        Ok(Some(located)) => located,
                        Ok(None) => continue,
                        Err(failure) => match failure.try_into_panic() {
                            Ok(panic) => std::panic::resume_unwind(panic),
                            Err(_) => continue,
                        },
                    };
                    // A Monitor with several addresses answers once per address.
                    if found.iter().any(|known| known.info.id == located.info.id) {
                        continue;
                    }
                    let is_wanted = wanted == Some(located.info.id.as_str());
                    found.push(located);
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

/// Where an announcement says its sender is. IPv4 only: that is what a Monitor
/// announces its endpoints on.
fn addresses_in(service: &ResolvedService) -> Vec<Address> {
    let announced_port = service.get_property_val_str(IP_CONTROL_PORT_ENTRY);
    let mut hosts: Vec<_> = service.get_addresses_v4().into_iter().collect();
    hosts.sort();
    hosts
        .into_iter()
        .map(|host| Address {
            host: host.to_string(),
            ip_control_port: ip_control_port(announced_port, host),
            device_info_port: service.get_port(),
        })
        .collect()
}

/// The port to speak IP Control on with whatever announced itself at `host`.
///
/// An announced port is only believed from this computer itself, which is where
/// a fake Monitor runs. Nothing else on the network gets to say which port an
/// access token is sent to.
fn ip_control_port(announced: Option<&str>, host: Ipv4Addr) -> u16 {
    announced
        .filter(|_| host.is_loopback())
        .and_then(|port| port.parse().ok())
        .unwrap_or(Address::IP_CONTROL_PORT)
}

/// Asks whatever is at `address` who it is. Anything that does not answer like
/// a Monitor is not one.
async fn identify(address: Address) -> Option<Located> {
    let info = MonitorClient::new(address.clone(), None)
        .ok()?
        .info()
        .await
        .ok()?;
    Some(Located { info, address })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fake_monitor_on_this_computer_says_which_port_its_ip_control_is_on() {
        assert_eq!(ip_control_port(Some("40123"), Ipv4Addr::LOCALHOST), 40123);
    }

    #[test]
    fn nothing_elsewhere_on_the_network_gets_to_say_where_ip_control_is() {
        assert_eq!(
            ip_control_port(Some("40123"), Ipv4Addr::new(192, 168, 1, 50)),
            Address::IP_CONTROL_PORT
        );
    }

    #[test]
    fn a_monitor_that_announces_no_port_is_on_the_standard_one() {
        assert_eq!(
            ip_control_port(None, Ipv4Addr::new(192, 168, 1, 50)),
            Address::IP_CONTROL_PORT
        );
    }
}
