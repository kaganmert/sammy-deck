//! Finding Monitors on the local network, against fake Monitors that announce
//! themselves the way a real one does.
//!
//! Every test announces on a port of its own, so it sees neither the fake
//! Monitors of other tests nor the real Monitors on the developer's network.

use std::time::Duration;

use sammy_deck_core::{
    Address, DiscoveredMonitor, Discovery, Error, MonitorInfo, PairingStore, SecretsFile,
};
use sammy_deck_fake_monitor::{Certificate, FakeMonitor, Options, unused_mdns_port};
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(5);

fn address_of(monitor: &FakeMonitor) -> Address {
    Address {
        host: monitor.host().to_owned(),
        ip_control_port: monitor.ip_control_port(),
        device_info_port: monitor.device_info_port(),
    }
}

/// A fake Monitor that announces itself on `mdns_port`.
async fn announced(mdns_port: u16, name: &str, id: &str, brightness: u8) -> FakeMonitor {
    FakeMonitor::start(Options {
        name: name.to_owned(),
        id: id.to_owned(),
        brightness,
        mdns_port: Some(mdns_port),
        ..Options::default()
    })
    .await
    .unwrap()
}

/// A store that looks for Monitors on `mdns_port`.
fn store_in(dir: &TempDir, mdns_port: u16) -> PairingStore {
    PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(mdns_port))
}

fn names(found: &[DiscoveredMonitor]) -> Vec<&str> {
    found
        .iter()
        .map(|monitor| monitor.info.name.as_str())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_on_the_network_is_found_with_its_identity_and_address() {
    let port = unused_mdns_port();
    let monitor = FakeMonitor::start(Options {
        mdns_port: Some(port),
        ..Options::default()
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();

    let found = store_in(&dir, port).discover().await.unwrap();

    assert_eq!(
        found,
        vec![DiscoveredMonitor {
            info: MonitorInfo {
                id: "uuid:00000000-fa4e-0000-0000-000000000001".to_owned(),
                name: "27\" Fake Monitor".to_owned(),
                model: "LS27C902PAUXUF".to_owned(),
            },
            address: address_of(&monitor),
            paired: false,
        }]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_found_on_the_network_is_marked_when_this_computer_is_paired_with_it() {
    let port = unused_mdns_port();
    let desk = announced(port, "Desk", "uuid:1", 25).await;
    let _window = announced(port, "Window", "uuid:2", 25).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    store.pair(address_of(&desk), WAIT).await.unwrap();

    let found = store.discover().await.unwrap();

    let paired: Vec<(&str, bool)> = found
        .iter()
        .map(|monitor| (monitor.info.name.as_str(), monitor.paired))
        .collect();
    assert_eq!(paired, [("Desk", true), ("Window", false)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn every_monitor_on_the_network_is_found_and_listed_by_name() {
    let port = unused_mdns_port();
    let _window = announced(port, "Window", "uuid:1", 25).await;
    let _desk = announced(port, "Desk", "uuid:2", 25).await;
    let dir = TempDir::new().unwrap();

    let found = store_in(&dir, port).discover().await.unwrap();

    assert_eq!(names(&found), ["Desk", "Window"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paired_monitor_that_moved_is_controlled_at_its_new_address() {
    let port = unused_mdns_port();
    let mut monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    monitor.move_to_another_address().await.unwrap();

    let brightness = store.open(&paired).unwrap().brightness().await.unwrap();

    assert_eq!(brightness.value(), 31);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_new_address_of_a_monitor_that_moved_is_remembered() {
    let port = unused_mdns_port();
    let mut monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    monitor.move_to_another_address().await.unwrap();
    store.open(&paired).unwrap().brightness().await.unwrap();

    let remembered = store_in(&dir, port).monitors().unwrap();

    assert_eq!(remembered[0].address, address_of(&monitor));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_says_where_it_found_a_monitor_that_moved() {
    let port = unused_mdns_port();
    let mut monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    monitor.move_to_another_address().await.unwrap();
    let client = store.open(&paired).unwrap();

    client.brightness().await.unwrap();

    assert_eq!(client.address(), address_of(&monitor));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paired_monitor_that_is_nowhere_to_be_found_is_reported_as_unreachable() {
    let port = unused_mdns_port();
    let monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    drop(monitor);

    let outcome = store.open(&paired).unwrap().brightness().await;

    assert!(matches!(outcome, Err(Error::Unreachable { .. })));
}

/// Starts another fake Monitor at the address `moved` has just left.
async fn at_the_address_left_by(
    old: &Address,
    mdns_port: u16,
    certificate: Option<Certificate>,
) -> FakeMonitor {
    FakeMonitor::start(Options {
        name: "Window".to_owned(),
        id: "uuid:2".to_owned(),
        brightness: 44,
        mdns_port: Some(mdns_port),
        ip_control_port: old.ip_control_port,
        device_info_port: old.device_info_port,
        certificate,
        ..Options::default()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn another_monitor_at_the_old_address_does_not_stand_in_for_the_one_that_moved() {
    let port = unused_mdns_port();
    let mut monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    let old = address_of(&monitor);
    monitor.move_to_another_address().await.unwrap();
    let _other = at_the_address_left_by(&old, port, None).await;

    let brightness = store.open(&paired).unwrap().brightness().await.unwrap();

    assert_eq!(brightness.value(), 31);
}

// Monitors may well all ship with the same certificate, in which case the
// certificate does not tell them apart.
#[tokio::test(flavor = "multi_thread")]
async fn another_monitor_with_the_same_certificate_at_the_old_address_does_not_end_the_pairing() {
    let port = unused_mdns_port();
    let mut monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    let old = address_of(&monitor);
    monitor.move_to_another_address().await.unwrap();
    let _other = at_the_address_left_by(&old, port, Some(monitor.certificate())).await;

    let brightness = store.open(&paired).unwrap().brightness().await.unwrap();

    assert_eq!(brightness.value(), 31);
}

/// Starts something that announces itself with the id of `monitor` but is not it:
/// it presents a certificate of its own.
async fn claiming_to_be(monitor_id: &str, mdns_port: u16) -> FakeMonitor {
    FakeMonitor::start(Options {
        id: monitor_id.to_owned(),
        mdns_port: Some(mdns_port),
        ..Options::default()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn something_that_only_claims_to_be_a_paired_monitor_is_not_taken_for_it() {
    let port = unused_mdns_port();
    let monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    drop(monitor);
    let _impostor = claiming_to_be("uuid:1", port).await;

    let outcome = store.open(&paired).unwrap().brightness().await;

    assert!(matches!(outcome, Err(Error::Unreachable { .. })));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_of_something_that_only_claims_to_be_a_paired_monitor_is_not_remembered() {
    let port = unused_mdns_port();
    let monitor = announced(port, "Desk", "uuid:1", 31).await;
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir, port);
    let paired = store.pair(address_of(&monitor), WAIT).await.unwrap();
    drop(monitor);
    let _impostor = claiming_to_be("uuid:1", port).await;
    let _ = store.open(&paired).unwrap().brightness().await;

    let remembered = store.monitors().unwrap();

    assert_eq!(remembered[0].address, paired.address);
}
