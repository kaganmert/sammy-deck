//! Probing a Monitor's Capabilities and reading or changing any of them, against
//! a fake Monitor that answers the way a ViewFinity S9 was observed to.

use std::time::Duration;

use sammy_deck_core::{
    Address, Capability, Change, Discovery, Error, PairedMonitor, PairingStore, Reading,
    SecretsFile, Value,
};
use sammy_deck_fake_monitor::{FakeMonitor, Options, unused_mdns_port};
use serde_json::json;
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(5);

fn capability(key: &str) -> &'static Capability {
    Capability::named(key).unwrap()
}

fn store_in(dir: &TempDir) -> PairingStore {
    PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(unused_mdns_port()))
}

async fn paired(monitor: &FakeMonitor, store: &PairingStore) -> PairedMonitor {
    let address = Address {
        host: monitor.host().to_owned(),
        ip_control_port: monitor.ip_control_port(),
        device_info_port: monitor.device_info_port(),
    };
    store.pair(address, WAIT).await.unwrap()
}

/// A fake Monitor, a store paired with it, and the Pairing.
async fn setup(options: Options) -> (FakeMonitor, TempDir, PairingStore, PairedMonitor) {
    let monitor = FakeMonitor::start(options).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    let pairing = paired(&monitor, &store).await;
    (monitor, dir, store, pairing)
}

fn keys(capabilities: &[&'static Capability]) -> Vec<&'static str> {
    capabilities
        .iter()
        .map(|capability| capability.key)
        .collect()
}

#[tokio::test]
async fn a_range_is_read_as_a_number() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let reading = store
        .open(&pairing)
        .unwrap()
        .read(capability("sharpness"))
        .await
        .unwrap();

    assert_eq!(reading, Reading::Value(Value::Number(10)));
}

#[tokio::test]
async fn a_range_is_changed_on_the_monitor() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;

    store
        .open(&pairing)
        .unwrap()
        .change(capability("contrast"), &Change::To(Value::Number(40)))
        .await
        .unwrap();

    assert_eq!(monitor.reported("contrast"), json!(40));
}

#[tokio::test]
async fn a_step_moves_a_range_from_where_it_is() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;

    store
        .open(&pairing)
        .unwrap()
        .change(capability("tint"), &Change::By(-3))
        .await
        .unwrap();

    assert_eq!(monitor.reported("tint"), json!(-3));
}

#[tokio::test]
async fn a_step_stops_at_the_end_of_the_range() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let reported = store
        .open(&pairing)
        .unwrap()
        .change(capability("sharpness"), &Change::By(100))
        .await
        .unwrap();

    assert_eq!(reported, Value::Number(20));
}

#[tokio::test]
async fn a_switch_is_read_as_on_or_off() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let reading = store
        .open(&pairing)
        .unwrap()
        .read(capability("mute"))
        .await
        .unwrap();

    assert_eq!(reading, Reading::Value(Value::Switch(false)));
}

#[tokio::test]
async fn a_switch_is_changed_in_the_monitors_own_words() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;

    store
        .open(&pairing)
        .unwrap()
        .change(capability("mute"), &Change::To(Value::Switch(true)))
        .await
        .unwrap();

    assert_eq!(monitor.reported("mute"), json!("muteOn"));
}

#[tokio::test]
async fn a_choice_is_read_as_the_monitor_words_it() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let reading = store
        .open(&pairing)
        .unwrap()
        .read(capability("picture-size"))
        .await
        .unwrap();

    assert_eq!(reading, Reading::Value(Value::Choice("16:9".to_owned())));
}

#[tokio::test]
async fn a_choice_is_changed_on_the_monitor() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;

    store
        .open(&pairing)
        .unwrap()
        .change(
            capability("picture-size"),
            &Change::To(Value::Choice("4:3".to_owned())),
        )
        .await
        .unwrap();

    assert_eq!(monitor.reported("pictureSize"), json!("4:3"));
}

#[tokio::test]
async fn a_choice_typed_in_another_case_is_sent_the_way_the_monitor_words_it() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;

    store
        .open(&pairing)
        .unwrap()
        .change(
            capability("game-mode"),
            &Change::To(Value::Choice("auto".to_owned())),
        )
        .await
        .unwrap();

    assert_eq!(monitor.reported("gameMode"), json!("Auto"));
}

#[tokio::test]
async fn a_value_the_monitor_does_not_accept_is_reported_as_refused() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let outcome = store
        .open(&pairing)
        .unwrap()
        .change(
            capability("picture-size"),
            &Change::To(Value::Choice("21:9".to_owned())),
        )
        .await;

    assert!(matches!(outcome, Err(Error::Refused { .. })));
}

#[tokio::test]
async fn a_capability_the_monitor_refuses_right_now_is_unavailable() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let reading = store
        .open(&pairing)
        .unwrap()
        .read(capability("color-tone"))
        .await
        .unwrap();

    assert_eq!(reading, Reading::Unavailable);
}

#[tokio::test]
async fn a_capability_the_monitor_does_not_have_is_reported_as_missing() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;

    let outcome = store
        .open(&pairing)
        .unwrap()
        .read(capability("game-mode"))
        .await;

    assert!(matches!(outcome, Err(Error::MissingCapability { .. })));
}

#[tokio::test]
async fn probing_finds_the_capabilities_the_monitor_has() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        missing: vec!["gameModeControl".to_owned(), "tintControl".to_owned()],
        ..Options::default()
    })
    .await;

    let found = store.open(&pairing).unwrap().probe().await.unwrap();

    let expected: Vec<&str> = Capability::all()
        .iter()
        .map(|capability| capability.key)
        .filter(|key| !["game-mode", "tint"].contains(key))
        .collect();
    let found: Vec<&str> = found.iter().map(|(capability, _)| capability.key).collect();
    assert_eq!(found, expected);
}

#[tokio::test]
async fn probing_changes_nothing_on_the_monitor() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;
    let before = monitor.everything_reported();

    store.open(&pairing).unwrap().probe().await.unwrap();

    assert_eq!(monitor.everything_reported(), before);
}

#[tokio::test]
async fn what_probing_found_is_remembered() {
    let (_monitor, dir, store, pairing) = setup(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;
    store.open(&pairing).unwrap().probe().await.unwrap();

    let remembered = store_in(&dir).capabilities(&pairing.id).unwrap().unwrap();

    assert!(!keys(&remembered).contains(&"game-mode") && keys(&remembered).contains(&"contrast"));
}

#[tokio::test]
async fn a_monitor_that_was_never_probed_has_no_remembered_capabilities() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    assert_eq!(store.capabilities(&pairing.id).unwrap(), None);
}

#[tokio::test]
async fn status_reads_every_capability_the_monitor_has() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;

    let status = store.open(&pairing).unwrap().status().await.unwrap();

    let volume = status
        .iter()
        .find(|(capability, _)| capability.key == "volume")
        .map(|(_, reading)| reading.clone());
    assert_eq!(
        (status.len(), volume),
        (
            Capability::all().len() - 1,
            Some(Reading::Value(Value::Number(15)))
        )
    );
}

#[tokio::test]
async fn status_does_not_probe_again_once_the_capabilities_are_remembered() {
    let (monitor, _dir, store, pairing) = setup(Options {
        missing: vec!["gameModeControl".to_owned(), "tintControl".to_owned()],
        ..Options::default()
    })
    .await;
    let client = store.open(&pairing).unwrap();
    client.probe().await.unwrap();
    let before = monitor.ip_control_requests();

    client.status().await.unwrap();

    assert_eq!(
        monitor.ip_control_requests() - before,
        Capability::all().len() - 2
    );
}

#[tokio::test]
async fn a_choice_offers_the_values_shipped_for_it_and_the_ones_the_monitor_reported() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;
    store
        .open(&pairing)
        .unwrap()
        .read(capability("picture-mode"))
        .await
        .unwrap();

    let known = store
        .known_values(&pairing.id, capability("picture-mode"))
        .unwrap();

    assert_eq!(known, ["Gen_327714"]);
}

#[tokio::test]
async fn a_value_the_monitor_accepted_is_remembered() {
    let (_monitor, dir, store, pairing) = setup(Options::default()).await;
    store
        .open(&pairing)
        .unwrap()
        .change(
            capability("picture-size"),
            &Change::To(Value::Choice("4:3".to_owned())),
        )
        .await
        .unwrap();

    let known = store_in(&dir)
        .known_values(&pairing.id, capability("picture-size"))
        .unwrap();

    assert_eq!(known, ["16:9", "4:3"]);
}

#[tokio::test]
async fn a_value_the_monitor_refused_is_not_remembered() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;
    let _ = store
        .open(&pairing)
        .unwrap()
        .change(
            capability("picture-size"),
            &Change::To(Value::Choice("21:9".to_owned())),
        )
        .await;

    let known = store
        .known_values(&pairing.id, capability("picture-size"))
        .unwrap();

    assert_eq!(known, ["16:9"]);
}

#[tokio::test]
async fn forgetting_a_pairing_forgets_what_was_learned_about_the_monitor() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;
    store.open(&pairing).unwrap().probe().await.unwrap();

    store.forget(&pairing.id).unwrap();

    assert_eq!(store.capabilities(&pairing.id).unwrap(), None);
}
