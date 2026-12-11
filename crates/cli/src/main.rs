//! The `sammy` command: control Samsung smart monitors from a terminal.

use std::io::{self, Write};
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use clap::{Parser, Subcommand};
use sammy_deck_core::{Address, Brightness, DiscoveredMonitor, Error, PairedMonitor, PairingStore};
use serde_json::{Value, json};

/// How long the prompt on the Monitor's screen is given to be approved.
const PAIRING_WAIT: Duration = Duration::from_secs(90);
/// What to check when a search of the network comes back empty.
const NOTHING_FOUND_ADVICE: &str = "A Monitor has to be switched on and on the same network as \
    this computer. If yours is, the network may be blocking discovery: pair by address with \
    sammy pair <HOST>";

#[derive(Parser)]
#[command(
    name = "sammy",
    version,
    about = "Control Samsung smart monitors over the local network"
)]
struct Cli {
    /// Print results as JSON
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Find the Monitors on the local network
    Discover,
    /// Pair this computer with a Monitor
    ///
    /// Without HOST, pairs with the Monitor found on the local network, and asks
    /// which one if there are several. The Monitor shows a prompt on its screen
    /// that has to be approved with its remote control. IP Remote must be enabled
    /// in the Monitor's network settings.
    Pair {
        /// IP address or host name of the Monitor, for when it is not found
        host: Option<String>,
        // Only a fake Monitor listens anywhere but the standard ports.
        #[arg(long, hide = true, default_value_t = Address::IP_CONTROL_PORT)]
        ip_control_port: u16,
        #[arg(long, hide = true, default_value_t = Address::DEVICE_INFO_PORT)]
        device_info_port: u16,
    },
    /// List the Monitors this computer is paired with
    List,
    /// Forget the Pairing with a Monitor
    Forget {
        /// Part of the Monitor's name, or its id
        monitor: String,
    },
    /// Show Brightness, or change it
    ///
    /// Brightness is on the Monitor's own scale of 0 to 50, the number its
    /// on-screen menu shows.
    Brightness {
        /// A value to set (20), or a number of steps to move (+5, -5)
        #[arg(allow_negative_numbers = true)]
        change: Option<BrightnessChange>,
        /// Only this Monitor: part of its name, or its id. Default: all of them
        #[arg(short, long)]
        monitor: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BrightnessChange {
    Set(Brightness),
    Step(i64),
}

impl FromStr for BrightnessChange {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number: i64 = text
            .parse()
            .map_err(|_| "expected a number such as 20, +5 or -5".to_owned())?;
        if text.starts_with(['+', '-']) {
            Ok(Self::Step(number))
        } else {
            Brightness::new(number)
                .map(Self::Set)
                .map_err(|error| error.to_string())
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("sammy: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<ExitCode> {
    let store = PairingStore::open_default()?;
    match cli.command {
        Command::Pair {
            host,
            ip_control_port,
            device_info_port,
        } => {
            let address = match host {
                Some(host) => Address {
                    host,
                    ip_control_port,
                    device_info_port,
                },
                None => unpaired_monitor_on_the_network(&store).await?,
            };
            pair(&store, address, cli.json).await
        }
        Command::Discover => discover(&store, cli.json).await,
        Command::List => list(&store, cli.json),
        Command::Forget { monitor } => forget(&store, &monitor, cli.json),
        Command::Brightness { change, monitor } => {
            brightness(&store, change, monitor.as_deref(), cli.json).await
        }
    }
}

async fn pair(store: &PairingStore, address: Address, as_json: bool) -> Result<ExitCode> {
    eprintln!("Approve the request on the Monitor's screen with its remote control...");
    let monitor = store.pair(address, PAIRING_WAIT).await?;
    if !monitor.is_smart_monitor() {
        eprintln!(
            "Note: model {} is not a smart monitor. It may work, but it is untested.",
            monitor.model
        );
    }
    if as_json {
        println!("{}", described(&monitor));
    } else {
        println!("Paired with {} ({})", monitor.name, monitor.model);
    }
    Ok(ExitCode::SUCCESS)
}

async fn discover(store: &PairingStore, as_json: bool) -> Result<ExitCode> {
    let found = store.discovery().monitors().await?;
    let paired = store.monitors()?;
    let is_paired =
        |monitor: &DiscoveredMonitor| paired.iter().any(|known| known.id == monitor.info.id);
    if as_json {
        let reports = found.iter().map(|monitor| {
            json!({
                "id": monitor.info.id,
                "name": monitor.info.name,
                "model": monitor.info.model,
                "host": monitor.address.host,
                "paired": is_paired(monitor),
                "smart_monitor": monitor.info.is_smart_monitor(),
            })
        });
        println!("{}", Value::Array(reports.collect()));
    } else if found.is_empty() {
        println!("No Monitors found. {NOTHING_FOUND_ADVICE}");
    } else {
        for monitor in &found {
            let mut line = summary(monitor);
            if is_paired(monitor) {
                line.push_str("  paired");
            }
            if !monitor.info.is_smart_monitor() {
                line.push_str("  untested: not a smart monitor");
            }
            println!("{line}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Where the Monitor to pair with is, when no address was given: the one Monitor
/// on the network this computer is not paired with yet, or the one the user
/// picks when there are several.
async fn unpaired_monitor_on_the_network(store: &PairingStore) -> Result<Address> {
    let found = store.discovery().monitors().await?;
    if found.is_empty() {
        bail!("no Monitors found. {NOTHING_FOUND_ADVICE}");
    }
    let paired = store.monitors()?;
    let unpaired: Vec<&DiscoveredMonitor> = found
        .iter()
        .filter(|monitor| paired.iter().all(|known| known.id != monitor.info.id))
        .collect();
    match unpaired.as_slice() {
        [] => {
            let names: Vec<&str> = found
                .iter()
                .map(|monitor| monitor.info.name.as_str())
                .collect();
            bail!(
                "this computer is already paired with every Monitor found: {}. \
                 To pair with one again, give its address: sammy pair <HOST>",
                names.join(", ")
            )
        }
        [only] => Ok(only.address.clone()),
        several => asked_which(several),
    }
}

/// Asks on the terminal which of several Monitors is meant.
fn asked_which(candidates: &[&DiscoveredMonitor]) -> Result<Address> {
    eprintln!("Found several Monitors:");
    for (index, monitor) in candidates.iter().enumerate() {
        eprintln!("  {}. {}", index + 1, summary(monitor));
    }
    eprint!("Which one? [1-{}]: ", candidates.len());
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if answer.is_empty() {
        // Nobody was there to answer, so nobody ended the line either.
        eprintln!();
    }
    answer
        .trim()
        .parse::<usize>()
        .ok()
        .and_then(|number| number.checked_sub(1))
        .and_then(|index| candidates.get(index))
        .map(|monitor| monitor.address.clone())
        .ok_or_else(|| {
            anyhow!("no Monitor was chosen. Pair with one by its address: sammy pair <HOST>")
        })
}

fn summary(monitor: &DiscoveredMonitor) -> String {
    format!(
        "{}  ({}, {})",
        monitor.info.name, monitor.info.model, monitor.address.host
    )
}

fn list(store: &PairingStore, as_json: bool) -> Result<ExitCode> {
    let monitors = store.monitors()?;
    if as_json {
        println!("{}", Value::Array(monitors.iter().map(described).collect()));
    } else if monitors.is_empty() {
        println!("No paired Monitors. Pair with one: sammy pair <HOST>");
    } else {
        for monitor in &monitors {
            println!(
                "{}  ({}, {})",
                monitor.name, monitor.model, monitor.address.host
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn forget(store: &PairingStore, query: &str, as_json: bool) -> Result<ExitCode> {
    let matches = selected(store.monitors()?, Some(query))?;
    let [monitor] = matches.as_slice() else {
        bail!(
            "\"{query}\" matches more than one Monitor: {}",
            names(&matches)
        );
    };
    store.forget(&monitor.id)?;
    if as_json {
        println!("{}", described(monitor));
    } else {
        println!("Forgot {}", monitor.name);
    }
    Ok(ExitCode::SUCCESS)
}

async fn brightness(
    store: &PairingStore,
    change: Option<BrightnessChange>,
    query: Option<&str>,
    as_json: bool,
) -> Result<ExitCode> {
    let monitors = selected(store.monitors()?, query)?;
    let mut reports = Vec::new();
    let mut failed = false;
    for monitor in &monitors {
        // One Monitor failing (switched off, say) must not stop the others.
        match brightness_of(store, monitor, change).await {
            Ok(value) => {
                if as_json {
                    reports.push(
                        json!({"monitor": monitor.name, "id": monitor.id, "brightness": value.value()}),
                    );
                } else {
                    println!("{}: {value}", monitor.name);
                }
            }
            Err(error) => {
                failed = true;
                if as_json {
                    reports.push(
                        json!({"monitor": monitor.name, "id": monitor.id, "error": format!("{error:#}")}),
                    );
                } else {
                    eprintln!("{}: {error:#}", monitor.name);
                }
            }
        }
    }
    if as_json {
        println!("{}", Value::Array(reports));
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

async fn brightness_of(
    store: &PairingStore,
    monitor: &PairedMonitor,
    change: Option<BrightnessChange>,
) -> Result<Brightness> {
    let client = store.open(monitor)?;
    let value = match change {
        None => client.brightness().await,
        Some(BrightnessChange::Set(value)) => client.set_brightness(value).await,
        Some(BrightnessChange::Step(delta)) => client.step_brightness(delta).await,
    };
    value.map_err(|error| match error {
        // The only way out of these is a new Pairing, so say how. The address is
        // the one the Monitor is at now, which may not be the recorded one.
        Error::PairingRejected | Error::MissingToken | Error::CertificateMismatch => {
            anyhow!("{error}. Pair again: sammy pair {}", client.address().host)
        }
        other => other.into(),
    })
}

/// The Monitors `query` refers to: all of them without a query, otherwise those
/// whose name contains it or whose id is exactly it.
fn selected(monitors: Vec<PairedMonitor>, query: Option<&str>) -> Result<Vec<PairedMonitor>> {
    if monitors.is_empty() {
        bail!("no paired Monitors. Pair with one first: sammy pair <HOST>");
    }
    let Some(query) = query else {
        return Ok(monitors);
    };
    let needle = query.to_lowercase();
    let known = names(&monitors);
    let matches: Vec<_> = monitors
        .into_iter()
        .filter(|monitor| monitor.id == query || monitor.name.to_lowercase().contains(&needle))
        .collect();
    if matches.is_empty() {
        return Err(anyhow!(
            "no paired Monitor matches \"{query}\". Paired: {known}"
        ));
    }
    Ok(matches)
}

fn names(monitors: &[PairedMonitor]) -> String {
    monitors
        .iter()
        .map(|monitor| monitor.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn described(monitor: &PairedMonitor) -> Value {
    json!({
        "id": monitor.id,
        "name": monitor.name,
        "model": monitor.model,
        "host": monitor.address.host,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: &str, name: &str) -> PairedMonitor {
        serde_json::from_value(json!({
            "id": id,
            "name": name,
            "model": "LS27C902PAUXUF",
            "address": {"host": "192.0.2.1"},
            "fingerprint": "00",
        }))
        .unwrap()
    }

    fn both() -> Vec<PairedMonitor> {
        vec![
            monitor("uuid:1", "27\" ViewFinity S9 Upright"),
            monitor("uuid:2", "27\" ViewFinity S9 - Desk"),
        ]
    }

    #[test]
    fn a_bare_number_sets_brightness() {
        assert_eq!(
            "20".parse(),
            Ok(BrightnessChange::Set(Brightness::new(20).unwrap()))
        );
    }

    #[test]
    fn a_signed_number_steps_brightness() {
        assert_eq!(
            ("+5".parse(), "-5".parse()),
            (
                Ok(BrightnessChange::Step(5)),
                Ok(BrightnessChange::Step(-5))
            )
        );
    }

    #[test]
    fn a_value_above_the_scale_is_refused_before_reaching_the_monitor() {
        assert_eq!(
            "51".parse::<BrightnessChange>(),
            Err("Brightness must be between 0 and 50, got 51".to_owned())
        );
    }

    #[test]
    fn something_that_is_not_a_number_is_refused() {
        assert!("bright".parse::<BrightnessChange>().is_err());
    }

    #[test]
    fn without_a_query_every_monitor_is_selected() {
        assert_eq!(selected(both(), None).unwrap().len(), 2);
    }

    #[test]
    fn a_query_selects_by_part_of_the_name_ignoring_case() {
        let chosen = selected(both(), Some("upright")).unwrap();

        assert_eq!(names(&chosen), "27\" ViewFinity S9 Upright");
    }

    #[test]
    fn a_query_selects_by_exact_id() {
        let chosen = selected(both(), Some("uuid:2")).unwrap();

        assert_eq!(names(&chosen), "27\" ViewFinity S9 - Desk");
    }

    #[test]
    fn a_query_that_matches_nothing_names_the_paired_monitors() {
        let error = selected(both(), Some("odyssey")).unwrap_err();

        assert_eq!(
            error.to_string(),
            "no paired Monitor matches \"odyssey\". Paired: 27\" ViewFinity S9 Upright, 27\" ViewFinity S9 - Desk"
        );
    }

    #[test]
    fn selecting_with_nothing_paired_says_how_to_pair() {
        let error = selected(Vec::new(), None).unwrap_err();

        assert_eq!(
            error.to_string(),
            "no paired Monitors. Pair with one first: sammy pair <HOST>"
        );
    }
}
