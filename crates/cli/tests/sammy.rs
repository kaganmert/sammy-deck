//! The `sammy` command, run as a real process against a fake Monitor.

use std::process::{Command, Output};

use sammy_deck_fake_monitor::{FakeMonitor, Options};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A `sammy` whose configuration lives in a throwaway directory, with access
/// tokens in a file there instead of the operating system's credential store.
struct Sammy {
    config: TempDir,
}

impl Sammy {
    fn new() -> Self {
        Self {
            config: TempDir::new().unwrap(),
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_sammy"))
            .args(args)
            .env("SAMMY_DECK_CONFIG_DIR", self.config.path())
            .env("SAMMY_DECK_SECRETS", "file")
            .output()
            .unwrap()
    }

    fn pair(&self, monitor: &FakeMonitor) -> Output {
        self.run(&[
            "pair",
            monitor.host(),
            "--ip-control-port",
            &monitor.ip_control_port().to_string(),
            "--device-info-port",
            &monitor.device_info_port().to_string(),
        ])
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

async fn fake(name: &str, id: &str, brightness: u8) -> FakeMonitor {
    FakeMonitor::start(Options {
        name: name.to_owned(),
        id: id.to_owned(),
        brightness,
        ..Options::default()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn pairing_names_the_monitor() {
    let monitor = fake("27\" Fake Monitor", "uuid:1", 25).await;

    let output = Sammy::new().pair(&monitor);

    assert_eq!(
        stdout(&output),
        "Paired with 27\" Fake Monitor (LS27C902PAUXUF)\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_without_a_value_shows_it() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    let output = sammy.run(&["brightness"]);

    assert_eq!(stdout(&output), "Desk: 35\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_with_a_value_sets_it_on_the_monitor() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    let output = sammy.run(&["brightness", "12"]);

    assert_eq!(
        (stdout(&output).as_str(), monitor.brightness()),
        ("Desk: 12\n", 12)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_with_a_negative_step_lowers_it() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    sammy.run(&["brightness", "-5"]);

    assert_eq!(monitor.brightness(), 30);
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_with_a_positive_step_raises_it() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    sammy.run(&["brightness", "+5"]);

    assert_eq!(monitor.brightness(), 40);
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_changes_every_paired_monitor_by_default() {
    let left = fake("Left", "uuid:1", 10).await;
    let right = fake("Right", "uuid:2", 20).await;
    let sammy = Sammy::new();
    sammy.pair(&left);
    sammy.pair(&right);

    sammy.run(&["brightness", "44"]);

    assert_eq!((left.brightness(), right.brightness()), (44, 44));
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_can_be_limited_to_one_monitor() {
    let left = fake("Left", "uuid:1", 10).await;
    let right = fake("Right", "uuid:2", 20).await;
    let sammy = Sammy::new();
    sammy.pair(&left);
    sammy.pair(&right);

    sammy.run(&["brightness", "44", "--monitor", "right"]);

    assert_eq!((left.brightness(), right.brightness()), (10, 44));
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_as_json_reports_each_monitor() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    let output = sammy.run(&["brightness", "--json"]);

    assert_eq!(
        serde_json::from_str::<Value>(&stdout(&output)).unwrap(),
        json!([{"monitor": "Desk", "id": "uuid:1", "brightness": 35}])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn one_unreachable_monitor_does_not_stop_the_others() {
    let gone = fake("Gone", "uuid:1", 10).await;
    let here = fake("Here", "uuid:2", 20).await;
    let sammy = Sammy::new();
    sammy.pair(&gone);
    sammy.pair(&here);
    drop(gone);

    let output = sammy.run(&["brightness", "30"]);

    assert_eq!((here.brightness(), output.status.code()), (30, Some(1)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_that_forgot_the_pairing_says_to_pair_again() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);
    monitor.revoke_pairing();

    let output = sammy.run(&["brightness"]);

    assert_eq!(
        stderr(&output),
        "Desk: the Monitor no longer accepts this computer's Pairing. Pair again: sammy pair 127.0.0.1\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn list_shows_paired_monitors() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    let output = sammy.run(&["list"]);

    assert_eq!(stdout(&output), "Desk  (LS27C902PAUXUF, 127.0.0.1)\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn forget_removes_the_pairing() {
    let monitor = fake("Desk", "uuid:1", 35).await;
    let sammy = Sammy::new();
    sammy.pair(&monitor);

    sammy.run(&["forget", "desk"]);

    assert_eq!(
        stdout(&sammy.run(&["list"])),
        "No paired Monitors. Pair with one: sammy pair <HOST>\n"
    );
}

#[test]
fn brightness_with_nothing_paired_says_how_to_pair() {
    let output = Sammy::new().run(&["brightness"]);

    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        (
            "sammy: no paired Monitors. Pair with one first: sammy pair <HOST>\n",
            Some(1)
        )
    );
}
