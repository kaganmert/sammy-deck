//! Pairing with a Monitor and changing its Brightness, against a fake Monitor.

use std::net::TcpListener;
use std::time::Duration;

use sammy_deck_core::{
    Address, Brightness, Discovery, Error, MonitorClient, PairedMonitor, PairingStore, SecretsFile,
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

/// A store that looks for Monitors that have moved on a port nothing announces
/// on, which keeps these tests off the developer's real network.
fn store_in(dir: &TempDir) -> PairingStore {
    PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(unused_mdns_port()))
}

async fn paired(monitor: &FakeMonitor, store: &PairingStore) -> PairedMonitor {
    store.pair(address_of(monitor), WAIT).await.unwrap()
}

#[tokio::test]
async fn pairing_records_who_the_monitor_is() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();

    let paired = paired(&monitor, &store_in(&dir)).await;

    assert_eq!(
        (
            paired.id.as_str(),
            paired.name.as_str(),
            paired.model.as_str()
        ),
        (
            "uuid:00000000-fa4e-0000-0000-000000000001",
            "27\" Fake Monitor",
            "LS27C902PAUXUF"
        )
    );
}

#[tokio::test]
async fn a_pairing_is_still_there_when_the_store_is_reopened() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let paired = paired(&monitor, &store_in(&dir)).await;

    let reopened = store_in(&dir);

    assert_eq!(reopened.monitors().unwrap(), vec![paired]);
}

#[tokio::test]
async fn pairing_again_replaces_the_earlier_pairing() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    paired(&monitor, &store).await;

    paired(&monitor, &store).await;

    assert_eq!(store.monitors().unwrap().len(), 1);
}

#[tokio::test]
async fn a_pairing_replaced_by_a_newer_one_is_reported_as_rejected() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let (this_dir, other_dir) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let this_computer = store_in(&this_dir);
    let client = this_computer
        .open(&paired(&monitor, &this_computer).await)
        .unwrap();

    paired(&monitor, &store_in(&other_dir)).await;

    assert!(matches!(
        client.brightness().await,
        Err(Error::PairingRejected)
    ));
}

#[tokio::test]
async fn a_declined_pairing_is_reported_and_nothing_is_stored() {
    let monitor = FakeMonitor::start(Options {
        approves_pairing: false,
        ..Options::default()
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);

    let outcome = store.pair(address_of(&monitor), WAIT).await;

    assert!(matches!(outcome, Err(Error::PairingDenied)));
    assert_eq!(store.monitors().unwrap(), vec![]);
}

#[tokio::test]
async fn pairing_with_a_monitor_that_has_ip_remote_off_says_that_it_is_off() {
    let monitor = FakeMonitor::start(Options {
        ip_remote: false,
        ..Options::default()
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);

    let outcome = store.pair(address_of(&monitor), WAIT).await;

    assert!(matches!(outcome, Err(Error::IpRemoteOff { .. })));
    assert_eq!(store.monitors().unwrap(), vec![]);
}

#[tokio::test]
async fn brightness_is_read_from_the_monitor() {
    let monitor = FakeMonitor::start(Options {
        brightness: 35,
        ..Options::default()
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let paired = paired(&monitor, &store).await;

    let brightness = store.open(&paired).unwrap().brightness().await.unwrap();

    assert_eq!(brightness.value(), 35);
}

#[tokio::test]
async fn brightness_changed_on_the_monitor_itself_is_seen() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let client = store.open(&paired(&monitor, &store).await).unwrap();

    monitor.set_brightness(7);

    assert_eq!(client.brightness().await.unwrap().value(), 7);
}

#[tokio::test]
async fn setting_brightness_changes_the_monitor() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let client = store.open(&paired(&monitor, &store).await).unwrap();

    let reported = client
        .set_brightness(Brightness::new(42).unwrap())
        .await
        .unwrap();

    assert_eq!((reported.value(), monitor.brightness()), (42, 42));
}

#[tokio::test]
async fn stepping_brightness_moves_from_the_current_value() {
    let monitor = FakeMonitor::start(Options {
        brightness: 20,
        ..Options::default()
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let client = store.open(&paired(&monitor, &store).await).unwrap();

    client.step_brightness(-5).await.unwrap();

    assert_eq!(monitor.brightness(), 15);
}

#[tokio::test]
async fn stepping_brightness_stops_at_the_top_of_the_scale() {
    let monitor = FakeMonitor::start(Options {
        brightness: 48,
        ..Options::default()
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let client = store.open(&paired(&monitor, &store).await).unwrap();

    let reported = client.step_brightness(10).await.unwrap();

    assert_eq!((reported.value(), monitor.brightness()), (50, 50));
}

#[tokio::test]
async fn a_monitor_that_forgot_the_pairing_is_reported_as_such() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let client = store.open(&paired(&monitor, &store).await).unwrap();

    monitor.revoke_pairing();

    assert!(matches!(
        client.brightness().await,
        Err(Error::PairingRejected)
    ));
}

#[tokio::test]
async fn a_different_certificate_at_the_same_address_is_refused() {
    let genuine = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let mut paired = paired(&genuine, &store).await;
    // Another device, with its own certificate, now answers where the Monitor was.
    let impostor = FakeMonitor::start(Options::default()).await.unwrap();
    paired.address = address_of(&impostor);

    let outcome = store.open(&paired).unwrap().brightness().await;

    assert!(matches!(outcome, Err(Error::CertificateMismatch)));
}

#[tokio::test]
async fn the_access_token_is_not_sent_to_a_device_with_a_different_certificate() {
    let genuine = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let mut paired = paired(&genuine, &store).await;
    let impostor = FakeMonitor::start(Options::default()).await.unwrap();
    paired.address = address_of(&impostor);

    let _ = store
        .open(&paired)
        .unwrap()
        .set_brightness(Brightness::new(1).unwrap())
        .await;

    assert_eq!(impostor.ip_control_requests(), 0);
}

#[tokio::test]
async fn an_address_where_nothing_listens_is_unreachable() {
    // Bind and drop to get a port that is certainly closed.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let address = Address {
        host: "127.0.0.1".to_owned(),
        ip_control_port: port,
        device_info_port: port,
    };

    let outcome = MonitorClient::new(address, None).unwrap().info().await;

    assert!(matches!(outcome, Err(Error::Unreachable { .. })));
}

#[tokio::test]
async fn forgetting_a_pairing_removes_the_monitor_and_its_access() {
    let monitor = FakeMonitor::start(Options::default()).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let paired = paired(&monitor, &store).await;

    let was_paired = store.forget(&paired.id).unwrap();

    assert!(was_paired);
    assert_eq!(store.monitors().unwrap(), vec![]);
    assert!(matches!(store.open(&paired), Err(Error::MissingToken)));
}

#[tokio::test]
async fn forgetting_an_unknown_monitor_reports_that_there_was_none() {
    let dir = TempDir::new().unwrap();

    assert!(!store_in(&dir).forget("uuid:unknown").unwrap());
}
