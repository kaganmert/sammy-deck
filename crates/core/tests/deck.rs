//! What the Deck shows and does about finding, pairing with and forgetting
//! Monitors, against fake Monitors.
//!
//! Every test announces on a port of its own, so it sees neither the fake
//! Monitors of other tests nor the real Monitors on the developer's network.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sammy_deck_core::{
    Address, Deck, Discovery, Found, LanguageChoice, LaunchAtLogin, PairedMonitor, PairingAttempt,
    PairingStore, Result, SecretsFile, Settings,
};
use sammy_deck_fake_monitor::{FakeMonitor, Options, unused_mdns_port};
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(5);

fn address_of(monitor: &FakeMonitor) -> Address {
    Address {
        host: monitor.host().to_owned(),
        ip_control_port: monitor.ip_control_port(),
        device_info_port: monitor.device_info_port(),
    }
}

/// The operating system's side of launch at login, stood in for. Clones share
/// it, as two launches of the app share the one operating system.
#[derive(Clone, Default)]
struct AtLogin(Arc<AtomicBool>);

impl LaunchAtLogin for AtLogin {
    fn is_on(&self) -> Result<bool> {
        Ok(self.0.load(Ordering::SeqCst))
    }

    fn turn(&self, on: bool) -> Result<()> {
        self.0.store(on, Ordering::SeqCst);
        Ok(())
    }
}

/// A Deck that keeps its Pairings and its Settings in `dir` and looks for
/// Monitors on `mdns_port`.
fn deck_in(dir: &TempDir, mdns_port: u16) -> Deck {
    deck_with(dir, mdns_port, AtLogin::default())
}

fn deck_with(dir: &TempDir, mdns_port: u16, at_login: AtLogin) -> Deck {
    let store = PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(mdns_port));
    let settings = Settings::new(dir.path(), Box::new(at_login));
    Deck::new(store, Arc::new(settings), WAIT)
}

/// The Monitor a Pairing was made with, which fails the test if none was.
fn paired(attempt: PairingAttempt) -> PairedMonitor {
    match attempt {
        PairingAttempt::Paired { monitor, .. } => monitor,
        other => panic!("no Pairing was made: {other:?}"),
    }
}

/// Whether a Pairing that was made came with the offer of launch at login.
fn offered(attempt: &PairingAttempt) -> bool {
    match attempt {
        PairingAttempt::Paired {
            offers_launch_at_login,
            ..
        } => *offers_launch_at_login,
        other => panic!("no Pairing was made: {other:?}"),
    }
}

/// A Deck that finds nothing on the network.
fn deck() -> (TempDir, Deck) {
    let dir = TempDir::new().unwrap();
    let deck = deck_in(&dir, unused_mdns_port());
    (dir, deck)
}

fn named(name: &str, id: &str) -> Options {
    Options {
        name: name.to_owned(),
        id: id.to_owned(),
        ..Options::default()
    }
}

fn names(monitors: &[PairedMonitor]) -> Vec<&str> {
    monitors
        .iter()
        .map(|monitor| monitor.name.as_str())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_monitors_found_say_which_are_paired_and_which_are_untested_tvs() {
    let port = unused_mdns_port();
    let announced = |name: &str, id: &str, model: &str| Options {
        model: model.to_owned(),
        mdns_port: Some(port),
        ..named(name, id)
    };
    let desk = FakeMonitor::start(announced("Desk", "uuid:desk", "LS27C902PAUXUF"))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(announced("Shelf", "uuid:shelf", "LS32BM801UUXEN"))
        .await
        .unwrap();
    let tv = FakeMonitor::start(announced("TV", "uuid:tv", "QE55S95BATXXC"))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let deck = deck_in(&dir, port);
    deck.pair_with(address_of(&desk)).await;

    let found = deck.find().await.unwrap();

    let found_as =
        |monitor: &FakeMonitor, name: &str, id: &str, model: &str, paired, untested| Found {
            id: id.to_owned(),
            name: name.to_owned(),
            model: model.to_owned(),
            address: address_of(monitor),
            paired,
            untested,
        };
    assert_eq!(
        found,
        vec![
            found_as(&desk, "Desk", "uuid:desk", "LS27C902PAUXUF", true, false),
            found_as(
                &shelf,
                "Shelf",
                "uuid:shelf",
                "LS32BM801UUXEN",
                false,
                false
            ),
            found_as(&tv, "TV", "uuid:tv", "QE55S95BATXXC", false, true),
        ]
    );
}

#[tokio::test]
async fn pairing_with_a_monitor_adds_it_to_the_monitors_the_deck_lists() {
    let monitor = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let (_dir, deck) = deck();

    let pairing = deck.pair_with(address_of(&monitor)).await;

    let listed = deck.monitors().unwrap();
    assert_eq!(names(&listed), vec!["Desk"]);
    assert_eq!(paired(pairing), listed[0]);
}

#[tokio::test]
async fn a_prompt_that_nobody_approves_ends_the_pairing_as_not_approved() {
    let monitor = FakeMonitor::start(Options {
        approves_pairing: false,
        ..Options::default()
    })
    .await
    .unwrap();
    let (_dir, deck) = deck();

    let pairing = deck.pair_with(address_of(&monitor)).await;

    assert_eq!(pairing, PairingAttempt::NotApproved);
    assert_eq!(deck.monitors().unwrap(), vec![]);
}

#[tokio::test]
async fn pairing_with_a_monitor_that_has_ip_remote_off_ends_by_saying_so() {
    let monitor = FakeMonitor::start(Options {
        ip_remote: false,
        ..Options::default()
    })
    .await
    .unwrap();
    let (_dir, deck) = deck();

    let pairing = deck.pair_with(address_of(&monitor)).await;

    assert_eq!(pairing, PairingAttempt::IpRemoteOff);
}

#[tokio::test]
async fn pairing_at_an_address_where_nothing_listens_ends_with_no_answer() {
    // Bind and drop to get a port that is certainly closed.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (_dir, deck) = deck();

    let pairing = deck
        .pair_with(Address {
            host: "127.0.0.1".to_owned(),
            ip_control_port: port,
            device_info_port: port,
        })
        .await;

    assert_eq!(pairing, PairingAttempt::NoAnswer);
}

#[tokio::test]
async fn pairing_with_something_that_is_not_a_samsung_monitor_ends_by_saying_so() {
    // Something else on the network that answers a web request.
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = other.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut asking, _) = other.accept().unwrap();
        let _request = asking.read(&mut [0; 1024]).unwrap();
        asking
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
            .unwrap();
    });
    let (_dir, deck) = deck();

    let pairing = deck
        .pair_with(Address {
            host: "127.0.0.1".to_owned(),
            ip_control_port: port,
            device_info_port: port,
        })
        .await;

    assert_eq!(pairing, PairingAttempt::NotAMonitor);
}

#[tokio::test]
async fn a_connection_lost_while_the_prompt_is_up_is_not_taken_for_ip_remote_being_off() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    monitor.hang_up();
    let (_dir, deck) = deck();

    let pairing = deck.pair_with(address_of(&monitor)).await;

    assert_eq!(pairing, PairingAttempt::NoAnswer);
}

#[tokio::test]
async fn pairing_at_a_typed_name_that_leads_nowhere_ends_with_no_answer() {
    let (_dir, deck) = deck();

    // A name under `.invalid` belongs to nobody, by RFC 2606.
    let pairing = deck.pair_at(" monitor.invalid ").await;

    assert_eq!(pairing, PairingAttempt::NoAnswer);
}

#[tokio::test]
async fn pairing_again_with_a_monitor_that_ended_the_pairing_asks_it_where_it_was_last_reached() {
    let monitor = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let (_dir, deck) = deck();
    deck.pair_with(address_of(&monitor)).await;
    monitor.revoke_pairing();

    let pairing = deck.pair_again("uuid:desk").await;

    let listed = deck.monitors().unwrap();
    assert_eq!(names(&listed), vec!["Desk"]);
    assert_eq!(paired(pairing), listed[0]);
    assert!(monitor.is_paired());
}

#[tokio::test]
async fn pairing_again_with_a_monitor_that_was_forgotten_meanwhile_says_it_is_not_paired() {
    let (_dir, deck) = deck();

    let pairing = deck.pair_again("uuid:desk").await;

    assert_eq!(
        pairing,
        PairingAttempt::Problem("this computer is not paired with that Monitor".to_owned())
    );
}

#[tokio::test]
async fn pairing_at_something_typed_that_is_not_an_address_asks_nothing_of_the_network() {
    let (_dir, deck) = deck();

    let pairing = deck.pair_at("http://192.168.1.50/").await;

    assert_eq!(pairing, PairingAttempt::NotAnAddress);
}

#[tokio::test]
async fn forgetting_a_monitor_takes_it_off_the_monitors_the_deck_lists() {
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(named("Shelf", "uuid:shelf"))
        .await
        .unwrap();
    let (_dir, deck) = deck();
    deck.pair_with(address_of(&desk)).await;
    deck.pair_with(address_of(&shelf)).await;

    deck.forget("uuid:desk").unwrap();

    assert_eq!(names(&deck.monitors().unwrap()), vec!["Shelf"]);
}

#[tokio::test]
async fn the_first_pairing_made_in_the_deck_offers_launch_at_login_and_no_later_one_does() {
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(named("Shelf", "uuid:shelf"))
        .await
        .unwrap();
    let (_dir, deck) = deck();

    let first = deck.pair_with(address_of(&desk)).await;
    let second = deck.pair_with(address_of(&shelf)).await;
    let again = deck.pair_again("uuid:desk").await;

    assert_eq!(
        (offered(&first), offered(&second), offered(&again)),
        (true, false, false)
    );
}

#[tokio::test]
async fn launch_at_login_is_not_offered_again_at_a_later_launch() {
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(named("Shelf", "uuid:shelf"))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    deck_in(&dir, unused_mdns_port())
        .pair_with(address_of(&desk))
        .await;

    let next_launch = deck_in(&dir, unused_mdns_port());
    let pairing = next_launch.pair_with(address_of(&shelf)).await;

    assert!(!offered(&pairing));
}

#[tokio::test]
async fn a_pairing_that_was_not_made_leaves_the_offer_for_the_one_that_is() {
    let declines = FakeMonitor::start(Options {
        approves_pairing: false,
        ..named("Shelf", "uuid:shelf")
    })
    .await
    .unwrap();
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let (_dir, deck) = deck();

    let not_made = deck.pair_with(address_of(&declines)).await;
    let made = deck.pair_with(address_of(&desk)).await;

    assert_eq!(not_made, PairingAttempt::NotApproved);
    assert!(offered(&made));
}

#[tokio::test]
async fn launch_at_login_that_is_on_already_is_not_offered_then_or_later() {
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(named("Shelf", "uuid:shelf"))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let at_login = AtLogin::default();
    at_login.turn(true).unwrap();
    let deck = deck_with(&dir, unused_mdns_port(), at_login.clone());

    let first = deck.pair_with(address_of(&desk)).await;
    at_login.turn(false).unwrap();
    let second = deck.pair_with(address_of(&shelf)).await;

    assert_eq!((offered(&first), offered(&second)), (false, false));
}

#[tokio::test]
async fn at_launch_the_deck_opens_while_no_monitor_is_paired() {
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let (_dir, deck) = deck();

    assert!(deck.opens_at_launch(false));

    deck.pair_with(address_of(&desk)).await;

    assert!(!deck.opens_at_launch(false));
}

#[tokio::test]
async fn a_launch_at_login_opens_no_window_even_with_no_monitor_paired() {
    let (_dir, deck) = deck();

    assert!(!deck.opens_at_launch(true));
}

#[tokio::test]
async fn choosing_a_language_leaves_the_pairings_as_they_were() {
    let desk = FakeMonitor::start(named("Desk", "uuid:desk"))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let deck = deck_in(&dir, unused_mdns_port());
    deck.pair_with(address_of(&desk)).await;
    let before = deck.monitors().unwrap();

    Settings::new(dir.path(), Box::new(AtLogin::default()))
        .choose_language(LanguageChoice::Turkish)
        .unwrap();

    assert_eq!(deck.monitors().unwrap(), before);
}
