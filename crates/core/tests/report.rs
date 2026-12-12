//! The anonymous probe report: what a Monitor answers, with nothing in it that
//! says whose Monitor it is.

use std::time::Duration;

use sammy_deck_core::{
    Address, Answer, Capability, Discovery, Error, PairedMonitor, PairingStore, ProbeReport,
    SecretsFile, Shape,
};
use sammy_deck_fake_monitor::{FakeMonitor, Options, unused_mdns_port};
use serde_json::json;
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(5);

/// A fake Monitor, a store paired with it, and the Pairing.
async fn setup(options: Options) -> (FakeMonitor, TempDir, PairingStore, PairedMonitor) {
    let monitor = FakeMonitor::start(options).await.unwrap();
    let dir = TempDir::new().unwrap();
    let store = PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(unused_mdns_port()));
    let address = Address {
        host: monitor.host().to_owned(),
        ip_control_port: monitor.ip_control_port(),
        device_info_port: monitor.device_info_port(),
    };
    let pairing = store.pair(address, WAIT).await.unwrap();
    (monitor, dir, store, pairing)
}

/// What the report says `method` answered.
fn answer_of<'a>(report: &'a ProbeReport, method: &str) -> Option<&'a Answer> {
    report
        .known
        .iter()
        .find(|known| known.method == method)
        .map(|known| &known.answer)
}

fn fields<const N: usize>(fields: [(&str, Shape); N]) -> Answer {
    Answer::Shape(Shape::Fields(
        fields
            .into_iter()
            .map(|(name, shape)| (name.to_owned(), shape))
            .collect(),
    ))
}

#[tokio::test]
async fn a_report_names_the_model() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        model: "LS32BM700UUXEN".to_owned(),
        ..Options::default()
    })
    .await;

    let report = store.open(&pairing).unwrap().report().await.unwrap();

    assert_eq!(report.model, "LS32BM700UUXEN");
}

#[tokio::test]
async fn a_report_gives_the_shape_of_what_a_method_answers_not_the_value() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let report = store.open(&pairing).unwrap().report().await.unwrap();

    assert_eq!(
        (
            answer_of(&report, "backlightControl"),
            answer_of(&report, "pictureModeControl")
        ),
        (
            Some(&fields([("backlight", Shape::Number)])),
            Some(&fields([("pictureMode", Shape::Text)]))
        )
    );
}

#[tokio::test]
async fn a_method_the_monitor_will_not_answer_is_reported_with_its_error_code() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let report = store.open(&pairing).unwrap().report().await.unwrap();

    assert_eq!(
        answer_of(&report, "colorToneControl"),
        Some(&Answer::Error(-32002))
    );
}

#[tokio::test]
async fn a_method_the_monitor_does_not_have_is_reported_as_missing() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;

    let report = store.open(&pairing).unwrap().report().await.unwrap();

    assert_eq!(
        answer_of(&report, "gameModeControl"),
        Some(&Answer::Missing)
    );
}

#[tokio::test]
async fn a_report_covers_the_method_of_every_capability() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let report = store.open(&pairing).unwrap().report().await.unwrap();

    assert_eq!(report.known.len(), Capability::all().len());
}

#[tokio::test]
async fn a_report_explores_nothing_unless_asked() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let report = store.open(&pairing).unwrap().report().await.unwrap();

    assert_eq!(report.explored, None);
}

#[tokio::test]
async fn exploring_finds_the_methods_that_exist_and_are_not_capabilities() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let report = store.open(&pairing).unwrap().explore().await.unwrap();

    // Of the methods a ViewFinity S9 has beyond its Capabilities, the three that
    // name something it has. Not the three that name something it does (remote
    // keys, volume and channel up and down), and nothing it does not have.
    let mut found: Vec<&str> = report
        .explored
        .iter()
        .flat_map(|explored| &explored.found)
        .map(|found| found.method)
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "artModeControl",
            "colorBoosterControl",
            "directChannelControl"
        ]
    );
}

#[tokio::test]
async fn exploring_finds_a_method_that_only_another_model_has() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        also_answers: vec![(
            "eyeSaverModeControl".to_owned(),
            json!({"eyeSaverMode": "Off"}),
        )],
        ..Options::default()
    })
    .await;

    let report = store.open(&pairing).unwrap().explore().await.unwrap();

    let found = report
        .explored
        .iter()
        .flat_map(|explored| &explored.found)
        .find(|found| found.method == "eyeSaverModeControl")
        .map(|found| &found.answer);
    assert_eq!(found, Some(&fields([("eyeSaverMode", Shape::Text)])));
}

#[tokio::test]
async fn exploring_says_how_many_method_names_it_tried() {
    let (_monitor, _dir, store, pairing) = setup(Options::default()).await;

    let report = store.open(&pairing).unwrap().explore().await.unwrap();

    assert!(
        report
            .explored
            .is_some_and(|explored| explored.tried > explored.found.len())
    );
}

#[tokio::test]
async fn exploring_changes_nothing_on_the_monitor() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;
    let before = monitor.everything_reported();

    store.open(&pairing).unwrap().explore().await.unwrap();

    assert_eq!(
        (
            monitor.everything_reported(),
            monitor.fields_beyond_the_token()
        ),
        (before, Vec::new())
    );
}

#[tokio::test]
async fn an_answer_that_is_not_a_result_is_reported_as_unreadable_and_nothing_else_is_lost() {
    let (_monitor, _dir, store, pairing) = setup(Options {
        also_answers: vec![("kvmSwitchControl".to_owned(), json!("PC-2"))],
        ..Options::default()
    })
    .await;

    let report = store.open(&pairing).unwrap().explore().await.unwrap();

    let found = report
        .explored
        .iter()
        .flat_map(|explored| &explored.found)
        .find(|found| found.method == "kvmSwitchControl")
        .map(|found| &found.answer);
    assert_eq!(
        (found, report.known.len()),
        (Some(&Answer::Unreadable), Capability::all().len())
    );
}

#[tokio::test]
async fn a_method_that_answers_as_if_the_token_were_unknown_does_not_end_the_report() {
    // -32700 is what a Monitor answers to a token it does not know. A method may
    // answer the same for want of a parameter.
    let (_monitor, _dir, store, pairing) = setup(Options {
        also_fails: vec![("pipControl".to_owned(), -32700)],
        ..Options::default()
    })
    .await;

    let report = store.open(&pairing).unwrap().explore().await.unwrap();

    let found = report
        .explored
        .iter()
        .flat_map(|explored| &explored.found)
        .find(|found| found.method == "pipControl")
        .map(|found| &found.answer);
    assert_eq!(found, Some(&Answer::Rejected));
}

#[tokio::test]
async fn a_pairing_the_monitor_no_longer_accepts_ends_the_report() {
    let (monitor, _dir, store, pairing) = setup(Options::default()).await;
    monitor.revoke_pairing();

    let outcome = store.open(&pairing).unwrap().explore().await;

    assert!(matches!(outcome, Err(Error::PairingRejected)));
}

#[tokio::test]
async fn nothing_the_monitor_answered_with_is_in_the_report() {
    let (monitor, _dir, store, pairing) = setup(Options {
        id: "uuid:6f1c2a9e-identifying".to_owned(),
        name: "Robin's study".to_owned(),
        also_answers: vec![(
            "networkStatusControl".to_owned(),
            json!({
                "macAddress": "A4:5E:60:C1:22:9B",
                "ssid": "RobinsHomeWifi",
                "ip": "10.11.12.13",
                "serialNumber": "0ABC3HDX900123",
            }),
        )],
        ..Options::default()
    })
    .await;
    // An Input can be renamed by its owner.
    monitor.set_reported("inputSource", json!("Robins-MacBook"));

    let report = store.open(&pairing).unwrap().explore().await.unwrap();

    // The values are only worth looking for if the method that answers with
    // them was reached.
    let reached = report
        .explored
        .iter()
        .flat_map(|explored| &explored.found)
        .find(|found| found.method == "networkStatusControl")
        .map(|found| found.answer.to_string());
    assert_eq!(
        reached.as_deref(),
        Some(r#"{"ip": string, "macAddress": string, "serialNumber": string, "ssid": string}"#)
    );
    let written = format!("{report}\n{}", report.to_json());
    let identifying = [
        "6f1c2a9e-identifying",
        "Robin",
        "A4:5E:60:C1:22:9B",
        "RobinsHomeWifi",
        "10.11.12.13",
        "0ABC3HDX900123",
        monitor.host(),
    ];
    let leaked: Vec<&str> = identifying
        .into_iter()
        .filter(|value| written.contains(value))
        .collect();
    assert_eq!(leaked, Vec::<&str>::new());
}
