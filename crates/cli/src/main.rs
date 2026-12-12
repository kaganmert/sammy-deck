//! The `sammy` command: control Samsung smart monitors from a terminal.

use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use clap::{Arg, ArgMatches, CommandFactory, FromArgMatches, Parser, Subcommand};
use sammy_deck_core::{
    Address, Capability, Change, DiscoveredMonitor, Error, Kind, PairedClient, PairedMonitor,
    PairingStore, ProbeReport, Reading, Value as Setpoint,
};
use serde_json::{Value, json};

/// How long the prompt on the Monitor's screen is given to be approved.
const PAIRING_WAIT: Duration = Duration::from_secs(90);
/// What to check when a search of the network comes back empty.
const NOTHING_FOUND_ADVICE: &str = "A Monitor has to be switched on and on the same network as \
    this computer. If yours is, the network may be blocking discovery: pair by address with \
    sammy pair <HOST>";
/// The arguments of the command each Capability gets.
const CHANGE: &str = "change";
const TO: &str = "to";
const MONITOR: &str = "monitor";
/// Where a probe report is welcome.
const REPORT_ISSUE: &str =
    "https://github.com/kaganmert/sammy-deck/issues/new?template=probe-report.yml";
const MONITOR_HELP: &str = "Only this Monitor: part of its name, or its id. Default: all of them";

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
        #[arg(long, hide = true, requires = "host", default_value_t = Address::IP_CONTROL_PORT)]
        ip_control_port: u16,
        #[arg(long, hide = true, requires = "host", default_value_t = Address::DEVICE_INFO_PORT)]
        device_info_port: u16,
    },
    /// List the Monitors this computer is paired with
    List,
    /// Forget the Pairing with a Monitor
    Forget {
        /// Part of the Monitor's name, or its id
        monitor: String,
    },
    /// Find out which Capabilities a Monitor has
    ///
    /// Asks the Monitor, without changing anything on it, and remembers the
    /// answer. Lists the command for each Capability and what it takes.
    ///
    /// With --report or --explore it prints a report to share with the project
    /// instead: what the Monitor answers, with everything that identifies it
    /// left out. Nothing is sent anywhere; sharing the report is up to you.
    Probe {
        /// Only this Monitor: part of its name, or its id. Default: all of them
        #[arg(short, long)]
        monitor: Option<String>,
        /// Print an anonymous report of what the Monitor answers
        #[arg(long)]
        report: bool,
        /// Like --report, and also try, still without changing anything, method
        /// names that are not Capabilities yet
        #[arg(long)]
        explore: bool,
    },
    /// Show what every Capability of a Monitor is at
    Status {
        /// Only this Monitor: part of its name, or its id. Default: all of them
        #[arg(short, long)]
        monitor: Option<String>,
    },
}

/// The whole command line: the commands above, and one for each Capability.
///
/// The Capability commands are kept out of the list of commands, which they
/// would bury, and listed together underneath it.
fn command() -> clap::Command {
    let keys: Vec<&str> = Capability::all()
        .iter()
        .map(|capability| capability.key)
        .collect();
    let listed = keys
        .chunks(5)
        .map(|row| format!("  {}", row.join(", ")))
        .collect::<Vec<_>>()
        .join("\n");
    Capability::all()
        .iter()
        .fold(Cli::command(), |command, capability| {
            command.subcommand(capability_command(capability).hide(true))
        })
        .after_help(format!(
            "Capabilities:\n  sammy <CAPABILITY> [CHANGE]  Show a Capability, or change it\n\n\
             {listed}\n\n  A Monitor has some of these: sammy probe lists the ones yours has."
        ))
}

/// `sammy <capability> [CHANGE]`: shows the Capability, or changes it.
fn capability_command(capability: &'static Capability) -> clap::Command {
    let name = capability.name;
    let (takes, about) = match capability.kind {
        Kind::Range { min, max } => (
            if min < 0 {
                "A value to set (2), or a number of steps to move (+1, -1). For a negative value: --to -2"
            } else {
                "A value to set (20), or a number of steps to move (+5, -5)"
            },
            format!(
                "{name} is on the Monitor's own scale of {min} to {max}, the number its \
                 on-screen menu shows."
            ),
        ),
        Kind::Switch { .. } => ("on or off", format!("{name} is on or off.")),
        Kind::Choice { .. } => (
            "The value to set, in the Monitor's own words",
            format!(
                "{name} is one of a set of words that the Monitor does not list. \
                 `sammy probe` shows the ones known so far; any other word is passed \
                 on for the Monitor to accept or refuse."
            ),
        ),
    };
    clap::Command::new(capability.key)
        .about(format!("Show {name}, or change it"))
        .long_about(format!("Show {name}, or change it\n\n{about}"))
        .arg(
            Arg::new(CHANGE)
                .value_name("CHANGE")
                .help(takes)
                .allow_negative_numbers(true)
                .value_parser(move |text: &str| capability.change_from(text)),
        )
        .arg(
            Arg::new(TO)
                .long("to")
                .value_name("VALUE")
                .help("The value to set, also where a sign would mean steps: --to -2")
                .allow_negative_numbers(true)
                .conflicts_with(CHANGE)
                .value_parser(move |text: &str| capability.value_from(text)),
        )
        .arg(
            Arg::new(MONITOR)
                .short('m')
                .long("monitor")
                .value_name("MONITOR")
                .help(MONITOR_HELP),
        )
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run(command().get_matches()).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("sammy: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(arguments: ArgMatches) -> Result<ExitCode> {
    let store = PairingStore::open_default()?;
    if let Some((key, arguments)) = arguments.subcommand()
        && let Some(capability) = Capability::named(key)
    {
        let change = arguments
            .get_one::<Setpoint>(TO)
            .map(|value| Change::To(value.clone()))
            .or_else(|| arguments.get_one::<Change>(CHANGE).cloned());
        return show_or_change(
            &store,
            capability,
            change.as_ref(),
            arguments.get_one::<String>(MONITOR).map(String::as_str),
            arguments.get_flag("json"),
        )
        .await;
    }
    let cli = Cli::from_arg_matches(&arguments)?;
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
        Command::Probe {
            monitor,
            report: wants_report,
            explore,
        } => {
            if wants_report || explore {
                report(&store, monitor.as_deref(), explore, cli.json).await
            } else {
                probe(&store, monitor.as_deref(), cli.json).await
            }
        }
        Command::Status { monitor } => status(&store, monitor.as_deref(), cli.json).await,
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
    let found = store.discover().await?;
    if as_json {
        let reports = found.iter().map(|monitor| {
            json!({
                "id": monitor.info.id,
                "name": monitor.info.name,
                "model": monitor.info.model,
                "host": monitor.address.host,
                "paired": monitor.paired,
                "smart_monitor": monitor.info.is_smart_monitor(),
            })
        });
        println!("{}", Value::Array(reports.collect()));
    } else if found.is_empty() {
        println!("No Monitors found. {NOTHING_FOUND_ADVICE}");
    } else {
        for monitor in &found {
            let paired = if monitor.paired { "  paired" } else { "" };
            println!("{}{paired}", summary(monitor));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Where the Monitor to pair with is, when no address was given: the one Monitor
/// on the network this computer is not paired with yet, or the one the user
/// picks when there are several.
async fn unpaired_monitor_on_the_network(store: &PairingStore) -> Result<Address> {
    let found = store.discover().await?;
    if found.is_empty() {
        bail!("no Monitors found. {NOTHING_FOUND_ADVICE}");
    }
    let unpaired: Vec<&DiscoveredMonitor> =
        found.iter().filter(|monitor| !monitor.paired).collect();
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

/// One line that tells a found Monitor from the others.
fn summary(monitor: &DiscoveredMonitor) -> String {
    let untested = if monitor.info.is_smart_monitor() {
        ""
    } else {
        "  untested: not a smart monitor"
    };
    format!(
        "{}  ({}, {}){untested}",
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

/// Shows a Capability of each Monitor, or changes it.
async fn show_or_change(
    store: &PairingStore,
    capability: &'static Capability,
    change: Option<&Change>,
    query: Option<&str>,
    as_json: bool,
) -> Result<ExitCode> {
    let monitors = selected(store.monitors()?, query)?;
    let outcomes = on_each(store, &monitors, async |monitor, client| {
        let Some(change) = change else {
            return client.read(capability).await.map_err(Into::into);
        };
        match client.change(capability, change).await {
            Ok(value) => Ok(Reading::Value(value)),
            // The Monitor will not list what it accepts, so say what is known.
            Err(error @ Error::Refused { .. }) => {
                let known = store.known_values(&monitor.id, capability)?;
                if known.is_empty() {
                    Err(error.into())
                } else {
                    Err(anyhow!("{error}. Known values: {}", known.join(", ")))
                }
            }
            Err(error) => Err(error.into()),
        }
    })
    .await;
    Ok(reported(
        &monitors,
        outcomes,
        as_json,
        |monitor, reading| format!("{}: {}", monitor.name, shown(reading)),
        |reading| json!({ capability.key: as_json_value(reading) }),
    ))
}

/// Shows what every Capability of each Monitor is at.
async fn status(store: &PairingStore, query: Option<&str>, as_json: bool) -> Result<ExitCode> {
    let monitors = selected(store.monitors()?, query)?;
    let outcomes = on_each(store, &monitors, async |_, client| {
        client.status().await.map_err(Into::into)
    })
    .await;
    Ok(reported(
        &monitors,
        outcomes,
        as_json,
        |monitor, readings| {
            let rows = readings
                .iter()
                .map(|(capability, reading)| (capability.name.to_owned(), shown(reading)));
            format!("{}\n{}", monitor.name, table(rows))
        },
        |readings| {
            let capabilities: serde_json::Map<String, Value> = readings
                .iter()
                .map(|(capability, reading)| (capability.key.to_owned(), as_json_value(reading)))
                .collect();
            json!({ "capabilities": capabilities })
        },
    ))
}

/// A Capability a Monitor turned out to have, with whether it reports it right
/// now and, for a choice, the values to offer.
struct Probed {
    capability: &'static Capability,
    available: bool,
    values: Vec<String>,
}

/// Asks each Monitor which Capabilities it has and lists them.
async fn probe(store: &PairingStore, query: Option<&str>, as_json: bool) -> Result<ExitCode> {
    let monitors = selected(store.monitors()?, query)?;
    let outcomes = on_each(store, &monitors, async |monitor, client| {
        let mut probed = Vec::new();
        for (capability, reading) in client.probe().await? {
            probed.push(Probed {
                capability,
                available: reading != Reading::Unavailable,
                values: store.known_values(&monitor.id, capability)?,
            });
        }
        anyhow::Ok(probed)
    })
    .await;
    Ok(reported(
        &monitors,
        outcomes,
        as_json,
        |monitor, probed| {
            let rows = probed.iter().map(|probed| {
                (
                    format!("sammy {}", probed.capability.key),
                    format!("{}, {}", probed.capability.name, probed.takes()),
                )
            });
            format!(
                "{} has {} Capabilities:\n{}",
                monitor.name,
                probed.len(),
                table(rows)
            )
        },
        |probed| json!({ "capabilities": probed.iter().map(Probed::as_json).collect::<Vec<_>>() }),
    ))
}

/// Prints an anonymous report of what each Monitor answers.
///
/// Unlike everything else `sammy` prints, nothing here says which Monitor it is
/// about: not the report, as text or as JSON, and not what is said about a
/// Monitor that could not be reported. Both streams are fit to paste.
async fn report(
    store: &PairingStore,
    query: Option<&str>,
    explore: bool,
    as_json: bool,
) -> Result<ExitCode> {
    let monitors = selected(store.monitors()?, query)?;
    let mut reports = Vec::new();
    let mut left_out = false;
    for monitor in &monitors {
        let report = match store.open(monitor) {
            Ok(client) if explore => client.explore().await,
            Ok(client) => client.report().await,
            Err(error) => Err(error),
        };
        match report {
            Ok(report) => reports.push(report),
            Err(error) => {
                left_out = true;
                eprintln!("{}", why_left_out(&error));
            }
        }
    }
    if left_out {
        eprintln!("sammy status says which Monitor, and more about why.");
    }
    if as_json {
        let reports: Vec<Value> = reports.iter().map(ProbeReport::to_json).collect();
        println!("{}", Value::Array(reports));
    } else if !reports.is_empty() {
        let reports: Vec<String> = reports.iter().map(ProbeReport::to_string).collect();
        println!("{}", reports.join("\n\n"));
    }
    if !reports.is_empty() {
        eprintln!(
            "\nNothing was sent anywhere. The report holds the model code and the shape of what \
             the Monitor answered to each method, not the answers themselves. Read it, and if \
             you want to share it, paste it into a new issue:\n{REPORT_ISSUE}"
        );
    }
    Ok(if left_out {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Why a Monitor is not in the report, without anything of the Monitor's in
/// it. An error's own text names the address, and may quote what the Monitor
/// answered.
fn why_left_out(error: &Error) -> &'static str {
    match error {
        Error::Unreachable { .. } => "A Monitor did not answer and is left out.",
        Error::PairingRejected | Error::MissingToken | Error::CertificateMismatch => {
            "A Monitor no longer accepts this computer's Pairing and is left out."
        }
        _ => "A Monitor could not be asked and is left out.",
    }
}

impl Probed {
    /// What the Capability's command takes, in a few words.
    fn takes(&self) -> String {
        if !self.available {
            return "unavailable right now".to_owned();
        }
        match self.capability.kind {
            Kind::Range { min, max } => format!("{min} to {max}"),
            Kind::Switch { .. } => "on or off".to_owned(),
            Kind::Choice { .. } if self.values.is_empty() => "no values known yet".to_owned(),
            Kind::Choice { .. } => format!("such as {}", self.values.join(", ")),
        }
    }

    fn as_json(&self) -> Value {
        let mut described = json!({
            "key": self.capability.key,
            "name": self.capability.name,
            "available": self.available,
        });
        match self.capability.kind {
            Kind::Range { min, max } => {
                described["kind"] = json!("range");
                described["min"] = json!(min);
                described["max"] = json!(max);
            }
            Kind::Switch { .. } => described["kind"] = json!("switch"),
            Kind::Choice { .. } => {
                described["kind"] = json!("choice");
                described["values"] = json!(self.values);
            }
        }
        described
    }
}

/// Runs `action` on each Monitor in turn. One Monitor failing (switched off,
/// say) does not stop the others.
async fn on_each<T>(
    store: &PairingStore,
    monitors: &[PairedMonitor],
    action: impl AsyncFn(&PairedMonitor, &PairedClient<'_>) -> Result<T>,
) -> Vec<Result<T>> {
    let mut outcomes = Vec::new();
    for monitor in monitors {
        let outcome = match store.open(monitor) {
            Ok(client) => action(monitor, &client)
                .await
                .map_err(|error| with_advice(error, &client.address().host)),
            Err(error) => Err(with_advice(error.into(), &monitor.address.host)),
        };
        outcomes.push(outcome);
    }
    outcomes
}

/// `error` with how to pair again, if a new Pairing is the only way out of it.
/// `host` is where the Monitor is now, which may not be its recorded address.
fn with_advice(error: anyhow::Error, host: &str) -> anyhow::Error {
    match error.downcast_ref::<Error>() {
        Some(Error::PairingRejected | Error::MissingToken | Error::CertificateMismatch) => {
            anyhow!("{error}. Pair again: sammy pair {host}")
        }
        _ => error,
    }
}

/// Prints what each Monitor answered: `text` of it, or as JSON the Monitor's
/// name and id with the fields of `fields`. Failures go to standard error, or
/// into the JSON. The exit code says whether every Monitor answered.
fn reported<T>(
    monitors: &[PairedMonitor],
    outcomes: Vec<Result<T>>,
    as_json: bool,
    text: impl Fn(&PairedMonitor, &T) -> String,
    fields: impl Fn(&T) -> Value,
) -> ExitCode {
    let mut reports = Vec::new();
    let mut failed = false;
    for (monitor, outcome) in monitors.iter().zip(outcomes) {
        let mut report = json!({"monitor": monitor.name, "id": monitor.id});
        match outcome {
            Ok(answer) if as_json => {
                if let (Some(report), Value::Object(fields)) =
                    (report.as_object_mut(), fields(&answer))
                {
                    report.extend(fields);
                }
            }
            Ok(answer) => println!("{}", text(monitor, &answer)),
            Err(error) => {
                failed = true;
                if as_json {
                    report["error"] = json!(format!("{error:#}"));
                } else {
                    eprintln!("{}: {error:#}", monitor.name);
                }
            }
        }
        reports.push(report);
    }
    if as_json {
        println!("{}", Value::Array(reports));
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Two columns, indented, the second lined up.
fn table(rows: impl Iterator<Item = (String, String)>) -> String {
    let rows: Vec<(String, String)> = rows.collect();
    let width = rows.iter().map(|(label, _)| label.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(label, value)| format!("  {label:<width$}  {value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn shown(reading: &Reading) -> String {
    match reading {
        Reading::Value(value) => value.to_string(),
        Reading::Unavailable => "unavailable".to_owned(),
        Reading::Unrecognized(answer) => answer.clone(),
    }
}

fn as_json_value(reading: &Reading) -> Value {
    match reading {
        Reading::Value(Setpoint::Number(number)) => json!(number),
        Reading::Value(Setpoint::Switch(on)) => json!(on),
        Reading::Value(Setpoint::Choice(word)) => json!(word),
        Reading::Unavailable => Value::Null,
        Reading::Unrecognized(answer) => json!(answer),
    }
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
