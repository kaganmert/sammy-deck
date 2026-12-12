//! What the Deck shows and does about finding, pairing with and forgetting
//! Monitors, against fake Monitors.
//!
//! Every test announces on a port of its own, so it sees neither the fake
//! Monitors of other tests nor the real Monitors on the developer's network.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use sammy_deck_core::{
    Address, Deck, Discovery, Found, PairedMonitor, PairingAttempt, PairingStore, SecretsFile,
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

/// A Deck that keeps its Pairings in `dir` and looks for Monitors on `mdns_port`.
fn deck_in(dir: &TempDir, mdns_port: u16) -> Deck {
    let store = PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(mdns_port));
    Deck::new(store, WAIT)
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
    assert_eq!(pairing, PairingAttempt::Paired(listed[0].clone()));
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
    assert_eq!(pairing, PairingAttempt::Paired(listed[0].clone()));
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
