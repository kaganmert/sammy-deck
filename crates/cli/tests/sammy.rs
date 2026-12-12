//! The `sammy` command, run as a real process against a fake Monitor.

use std::io::Write;
use std::process::{Command, Output, Stdio};

use sammy_deck_fake_monitor::{FakeMonitor, Options, unused_mdns_port};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A `sammy` whose configuration lives in a throwaway directory, with access
/// tokens in a file there instead of the operating system's credential store.
///
/// It looks for Monitors on an mDNS port of its own, so it finds the fake
/// Monitors started with [`Sammy::announced`] and nothing else: neither the fake
/// Monitors of other tests nor the real Monitors on the developer's network.
struct Sammy {
    config: TempDir,
    mdns_port: u16,
}

impl Sammy {
    fn new() -> Self {
        Self {
            config: TempDir::new().unwrap(),
            mdns_port: unused_mdns_port(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sammy"));
        command
            .args(args)
            .env("SAMMY_DECK_CONFIG_DIR", self.config.path())
            .env("SAMMY_DECK_SECRETS", "file")
            .env("SAMMY_DECK_MDNS_PORT", self.mdns_port.to_string());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    /// Runs `sammy` with `answer` typed at whatever it asks.
    fn run_answering(&self, args: &[&str], answer: &str) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(answer.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    /// A fake Monitor this `sammy` finds when it searches the network.
    async fn announced(&self, name: &str, id: &str, brightness: u8) -> FakeMonitor {
        FakeMonitor::start(Options {
            name: name.to_owned(),
            id: id.to_owned(),
            brightness,
            mdns_port: Some(self.mdns_port),
            ..Options::default()
        })
        .await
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

#[tokio::test(flavor = "multi_thread")]
async fn discover_lists_the_monitors_on_the_network_by_name() {
    let sammy = Sammy::new();
    let _window = sammy.announced("Window", "uuid:1", 25).await;
    let _desk = sammy.announced("Desk", "uuid:2", 25).await;

    let output = sammy.run(&["discover"]);

    assert_eq!(
        stdout(&output),
        "Desk  (LS27C902PAUXUF, 127.0.0.1)\nWindow  (LS27C902PAUXUF, 127.0.0.1)\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn discover_marks_the_monitors_this_computer_is_paired_with() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;
    let _window = sammy.announced("Window", "uuid:2", 25).await;
    sammy.pair(&desk);

    let output = sammy.run(&["discover"]);

    assert_eq!(
        stdout(&output),
        "Desk  (LS27C902PAUXUF, 127.0.0.1)  paired\nWindow  (LS27C902PAUXUF, 127.0.0.1)\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn discover_marks_a_samsung_tv_as_untested() {
    let sammy = Sammy::new();
    let _tv = FakeMonitor::start(Options {
        name: "Living Room".to_owned(),
        model: "QE55S95DATXXH".to_owned(),
        mdns_port: Some(sammy.mdns_port),
        ..Options::default()
    })
    .await
    .unwrap();

    let output = sammy.run(&["discover"]);

    assert_eq!(
        stdout(&output),
        "Living Room  (QE55S95DATXXH, 127.0.0.1)  untested: not a smart monitor\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn discover_prints_json_when_asked() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;
    sammy.pair(&desk);

    let output = sammy.run(&["discover", "--json"]);

    assert_eq!(
        serde_json::from_str::<Value>(&stdout(&output)).unwrap(),
        json!([{
            "id": "uuid:1",
            "name": "Desk",
            "model": "LS27C902PAUXUF",
            "host": "127.0.0.1",
            "paired": true,
            "smart_monitor": true,
        }])
    );
}

#[test]
fn discover_says_what_to_check_when_it_finds_nothing() {
    let output = Sammy::new().run(&["discover"]);

    assert_eq!(
        stdout(&output),
        "No Monitors found. A Monitor has to be switched on and on the same network as this computer. \
         If yours is, the network may be blocking discovery: pair by address with sammy pair <HOST>\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_without_an_address_pairs_with_the_only_monitor_found() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;

    let output = sammy.run(&["pair"]);

    assert_eq!(
        (stdout(&output).as_str(), desk.is_paired()),
        ("Paired with Desk (LS27C902PAUXUF)\n", true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_without_an_address_passes_over_monitors_that_are_already_paired() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;
    let _window = sammy.announced("Window", "uuid:2", 25).await;
    sammy.pair(&desk);

    let output = sammy.run(&["pair"]);

    assert_eq!(stdout(&output), "Paired with Window (LS27C902PAUXUF)\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_without_an_address_asks_which_monitor_when_it_finds_several() {
    let sammy = Sammy::new();
    let _desk = sammy.announced("Desk", "uuid:1", 25).await;
    let _window = sammy.announced("Window", "uuid:2", 25).await;

    let output = sammy.run_answering(&["pair"], "2\n");

    assert_eq!(
        (stderr(&output).as_str(), stdout(&output).as_str()),
        (
            "Found several Monitors:\n  \
             1. Desk  (LS27C902PAUXUF, 127.0.0.1)\n  \
             2. Window  (LS27C902PAUXUF, 127.0.0.1)\n\
             Which one? [1-2]: \
             Approve the request on the Monitor's screen with its remote control...\n",
            "Paired with Window (LS27C902PAUXUF)\n"
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_without_an_address_pairs_with_none_when_the_question_goes_unanswered() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;
    let window = sammy.announced("Window", "uuid:2", 25).await;

    let output = sammy.run(&["pair"]);

    assert_eq!(
        (output.status.code(), desk.is_paired(), window.is_paired()),
        (Some(1), false, false)
    );
}

#[test]
fn pair_without_an_address_says_what_to_do_when_it_finds_no_monitor() {
    let output = Sammy::new().run(&["pair"]);

    assert_eq!(
        stderr(&output),
        "sammy: no Monitors found. A Monitor has to be switched on and on the same network as this computer. \
         If yours is, the network may be blocking discovery: pair by address with sammy pair <HOST>\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_without_an_address_says_so_when_every_monitor_found_is_already_paired() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;
    sammy.pair(&desk);

    let output = sammy.run(&["pair"]);

    assert_eq!(
        stderr(&output),
        "sammy: this computer is already paired with every Monitor found: Desk. \
         To pair with one again, give its address: sammy pair <HOST>\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn brightness_follows_a_monitor_that_moved_to_another_address() {
    let sammy = Sammy::new();
    let mut desk = sammy.announced("Desk", "uuid:1", 31).await;
    sammy.pair(&desk);
    desk.move_to_another_address().await.unwrap();

    let output = sammy.run(&["brightness"]);

    assert_eq!(stdout(&output), "Desk: 31\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_without_an_address_pairs_with_none_when_the_answer_is_not_one_of_the_choices() {
    let sammy = Sammy::new();
    let desk = sammy.announced("Desk", "uuid:1", 25).await;
    let window = sammy.announced("Window", "uuid:2", 25).await;

    let output = sammy.run_answering(&["pair"], "3\n");

    assert_eq!(
        (output.status.code(), desk.is_paired(), window.is_paired()),
        (Some(1), false, false)
    );
}

#[test]
fn the_ports_of_a_fake_monitor_are_only_accepted_together_with_its_address() {
    let output = Sammy::new().run(&["pair", "--ip-control-port", "1516"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn an_mdns_port_that_is_not_a_port_is_refused_instead_of_searching_the_real_network() {
    let output = Sammy::new()
        .command(&["discover"])
        .env("SAMMY_DECK_MDNS_PORT", "not-a-port")
        .output()
        .unwrap();

    assert_eq!(
        stderr(&output),
        "sammy: could not search the local network for Monitors: \
         SAMMY_DECK_MDNS_PORT is set to \"not-a-port\", which is not a port number\n"
    );
}

/// A `sammy` paired with one fake Monitor called Desk.
async fn paired_with(options: Options) -> (Sammy, FakeMonitor) {
    let sammy = Sammy::new();
    let monitor = FakeMonitor::start(Options {
        name: "Desk".to_owned(),
        id: "uuid:1".to_owned(),
        ..options
    })
    .await
    .unwrap();
    sammy.pair(&monitor);
    (sammy, monitor)
}

/// What a listing says next to `label`: the rest of the line that starts with it.
fn beside(listing: &str, label: &str) -> Option<String> {
    listing
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix(label))
        .find(|rest| rest.starts_with(' '))
        .map(|rest| rest.trim().to_owned())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_capability_without_a_value_shows_it() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["contrast"]);

    assert_eq!(stdout(&output), "Desk: 50\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_capability_with_a_value_sets_it_on_the_monitor() {
    let (sammy, monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["sharpness", "12"]);

    assert_eq!(
        (stdout(&output).as_str(), monitor.reported("sharpness")),
        ("Desk: 12\n", json!(12))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_number_moves_a_range_by_that_many_steps() {
    let (sammy, monitor) = paired_with(Options::default()).await;

    sammy.run(&["volume", "+5"]);

    assert_eq!(monitor.reported("volume"), json!(20));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_negative_value_is_set_with_the_to_option() {
    let (sammy, monitor) = paired_with(Options::default()).await;

    sammy.run(&["tint", "--to", "-3"]);

    assert_eq!(monitor.reported("tint"), json!(-3));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_outside_a_range_is_refused_without_asking_the_monitor() {
    let (sammy, monitor) = paired_with(Options::default()).await;
    let before = monitor.ip_control_requests();

    let output = sammy.run(&["contrast", "51"]);

    assert_eq!(
        (
            output.status.code(),
            stderr(&output).contains("Contrast must be between 0 and 50, got 51"),
            monitor.ip_control_requests() - before
        ),
        (Some(2), true, 0)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_is_turned_on_with_the_word_on() {
    let (sammy, monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["mute", "on"]);

    assert_eq!(
        (stdout(&output).as_str(), monitor.reported("mute")),
        ("Desk: On\n", json!("muteOn"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_choice_is_set_to_the_word_given() {
    let (sammy, monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["picture-size", "4:3"]);

    assert_eq!(
        (stdout(&output).as_str(), monitor.reported("pictureSize")),
        ("Desk: 4:3\n", json!("4:3"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_the_monitor_refuses_is_answered_with_the_values_known_to_work() {
    let (sammy, _monitor) = paired_with(Options::default()).await;
    sammy.run(&["picture-size", "4:3"]);

    let output = sammy.run(&["picture-size", "21:9"]);

    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        (
            "Desk: the Monitor did not accept 21:9 for Picture Size (it answered: Server error). \
             Known values: 16:9, 4:3\n",
            Some(1)
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_capability_the_monitor_will_not_report_right_now_is_shown_as_unavailable() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["color-tone"]);

    assert_eq!(stdout(&output), "Desk: unavailable\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_capability_the_monitor_does_not_have_is_reported_as_missing() {
    let (sammy, _monitor) = paired_with(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;

    let output = sammy.run(&["game-mode"]);

    assert_eq!(
        (stderr(&output).as_str(), output.status.code()),
        ("Desk: this Monitor does not have Game Mode\n", Some(1))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_capability_prints_json_when_asked() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["mute", "--json"]);

    assert_eq!(
        serde_json::from_str::<Value>(&stdout(&output)).unwrap(),
        json!([{"monitor": "Desk", "id": "uuid:1", "mute": false}])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn status_shows_every_capability_of_the_monitor_by_its_menu_name() {
    let (sammy, _monitor) = paired_with(Options {
        brightness: 35,
        ..Options::default()
    })
    .await;

    let listing = stdout(&sammy.run(&["status"]));

    assert_eq!(
        (
            listing.lines().next(),
            beside(&listing, "Brightness").as_deref(),
            beside(&listing, "Tint (G/R)").as_deref(),
            beside(&listing, "Mute").as_deref(),
            beside(&listing, "Picture Size").as_deref(),
            beside(&listing, "Color Tone").as_deref(),
        ),
        (
            Some("Desk"),
            Some("35"),
            Some("0"),
            Some("Off"),
            Some("16:9"),
            Some("unavailable"),
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn status_leaves_out_what_the_monitor_does_not_have() {
    let (sammy, _monitor) = paired_with(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;

    let listing = stdout(&sammy.run(&["status"]));

    assert_eq!(beside(&listing, "Game Mode"), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn status_prints_json_when_asked() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["status", "--json"]);

    let status: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let capabilities = &status[0]["capabilities"];
    assert_eq!(
        (
            &status[0]["monitor"],
            &capabilities["brightness"],
            &capabilities["mute"],
            &capabilities["picture-size"],
            &capabilities["color-tone"],
        ),
        (
            &json!("Desk"),
            &json!(25),
            &json!(false),
            &json!("16:9"),
            &Value::Null,
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn probe_lists_the_command_for_each_capability_with_what_it_takes() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let listing = stdout(&sammy.run(&["probe"]));

    assert_eq!(
        (
            listing.lines().next(),
            beside(&listing, "sammy contrast").as_deref(),
            beside(&listing, "sammy shadow-detail").as_deref(),
            beside(&listing, "sammy mute").as_deref(),
            beside(&listing, "sammy game-mode").as_deref(),
            beside(&listing, "sammy picture-mode").as_deref(),
            beside(&listing, "sammy color-tone").as_deref(),
        ),
        (
            Some("Desk has 26 Capabilities:"),
            Some("Contrast, 0 to 50"),
            Some("Shadow Detail, -5 to 5"),
            Some("Mute, on or off"),
            Some("Game Mode, such as Off, On, Auto"),
            Some("Picture Mode, such as Gen_327714"),
            Some("Color Tone, unavailable right now"),
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn probe_leaves_out_what_the_monitor_does_not_have() {
    let (sammy, _monitor) = paired_with(Options {
        missing: vec!["gameModeControl".to_owned()],
        ..Options::default()
    })
    .await;

    let listing = stdout(&sammy.run(&["probe"]));

    assert_eq!(
        (listing.lines().next(), beside(&listing, "sammy game-mode")),
        (Some("Desk has 25 Capabilities:"), None)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn probe_prints_json_when_asked() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["probe", "--json"]);

    let probed: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let capabilities = probed[0]["capabilities"].as_array().unwrap();
    assert_eq!(
        (
            &capabilities[0],
            capabilities
                .iter()
                .find(|capability| capability["key"] == "picture-size"),
            capabilities
                .iter()
                .find(|capability| capability["key"] == "mute"),
        ),
        (
            &json!({"key": "brightness", "name": "Brightness", "available": true, "kind": "range", "min": 0, "max": 50}),
            Some(
                &json!({"key": "picture-size", "name": "Picture Size", "available": true, "kind": "choice", "values": ["16:9"]})
            ),
            Some(&json!({"key": "mute", "name": "Mute", "available": true, "kind": "switch"})),
        )
    );
}

#[test]
fn help_keeps_the_capability_commands_apart_from_the_others() {
    let sammy = Sammy::new();

    let help = stdout(&sammy.run(&["--help"]));

    let (commands, capabilities) = help.split_once("Capabilities:").unwrap_or((&help, ""));
    assert_eq!(
        (
            commands.contains("picture-mode"),
            capabilities.contains("picture-mode"),
            capabilities.contains("sammy probe"),
        ),
        (false, true, true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_to_option_sets_a_value_that_a_bare_number_would_step_by() {
    let (sammy, monitor) = paired_with(Options::default()).await;

    sammy.run(&["volume", "--to", "+5"]);

    assert_eq!(monitor.reported("volume"), json!(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_and_the_to_option_cannot_be_given_together() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["volume", "20", "--to", "30"]);

    assert_eq!(output.status.code(), Some(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn status_shows_an_answer_it_does_not_understand_as_it_came() {
    let (sammy, monitor) = paired_with(Options::default()).await;
    monitor.set_reported("mute", json!("muteMaybe"));

    let listing = stdout(&sammy.run(&["status"]));

    assert_eq!(
        (
            beside(&listing, "Mute").as_deref(),
            beside(&listing, "Volume").as_deref()
        ),
        (Some("muteMaybe"), Some("15"))
    );
}

/// A fake Monitor that answers with something identifying wherever it can, a
/// `sammy` paired with it, and every identifying value: the ones it was set up
/// with, and the access token and address `sammy` holds for it.
async fn paired_with_an_identifiable_monitor() -> (Sammy, FakeMonitor, Vec<String>) {
    let sammy = Sammy::new();
    let monitor = FakeMonitor::start(Options {
        id: "uuid:6f1c2a9e-identifying".to_owned(),
        name: "Robin's study".to_owned(),
        also_answers: vec![
            (
                "networkStatusControl".to_owned(),
                json!({
                    "macAddress": "A4:5E:60:C1:22:9B",
                    "ssid": "RobinsHomeWifi",
                    "ip": "10.11.12.13",
                    "serialNumber": "0ABC3HDX900123",
                }),
            ),
            // Not even a result object: SammyDeck cannot read this one at all.
            ("kvmSwitchControl".to_owned(), json!("KVM-0451-upstairs")),
        ],
        ..Options::default()
    })
    .await
    .unwrap();
    // An Input can be renamed by its owner.
    monitor.set_reported("inputSource", json!("Robins-MacBook"));
    sammy.pair(&monitor);

    let secrets = std::fs::read_to_string(sammy.config.path().join("secrets.json")).unwrap();
    let secrets: Value = serde_json::from_str(&secrets).unwrap();
    let token = secrets
        .as_object()
        .and_then(|tokens| tokens.values().next())
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let identifying = [
        "6f1c2a9e-identifying",
        "Robin",
        "A4:5E:60:C1:22:9B",
        "RobinsHomeWifi",
        "10.11.12.13",
        "0ABC3HDX900123",
        "KVM-0451-upstairs",
        monitor.host(),
        &token,
    ]
    .map(str::to_owned)
    .to_vec();
    (sammy, monitor, identifying)
}

/// The values of `identifying` that turn up in what a command printed, on
/// either stream.
fn leaked<'a>(output: &Output, identifying: &'a [String]) -> Vec<&'a str> {
    let printed = format!("{}\n{}", stdout(output), stderr(output));
    identifying
        .iter()
        .map(String::as_str)
        .filter(|value| printed.contains(value))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_report_names_the_model_and_the_shape_of_what_each_method_answers() {
    let (sammy, _monitor) = paired_with(Options {
        model: "LS32BM700UUXEN".to_owned(),
        missing: vec!["tintControl".to_owned()],
        ..Options::default()
    })
    .await;

    let report = stdout(&sammy.run(&["probe", "--report"]));

    assert_eq!(
        (
            beside(&report, "Model:").as_deref(),
            beside(&report, "backlightControl").as_deref(),
            beside(&report, "colorToneControl").as_deref(),
            beside(&report, "tintControl").as_deref(),
        ),
        (
            Some("LS32BM700UUXEN"),
            Some(r#"{"backlight": number}"#),
            Some("error -32002"),
            Some("missing"),
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_report_has_nothing_in_it_that_identifies_the_monitor() {
    let (sammy, _monitor, identifying) = paired_with_an_identifiable_monitor().await;

    let output = sammy.run(&["probe", "--explore"]);

    // The values are only worth looking for if the methods that answer with
    // them were reached, which the first two lines show.
    let report = stdout(&output);
    assert_eq!(
        (
            beside(&report, "networkStatusControl").as_deref(),
            beside(&report, "kvmSwitchControl").as_deref(),
            output.status.code(),
            leaked(&output, &identifying)
        ),
        (
            Some(r#"{"ip": string, "macAddress": string, "serialNumber": string, "ssid": string}"#),
            Some("unreadable"),
            Some(0),
            Vec::new()
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_report_as_json_has_nothing_in_it_that_identifies_the_monitor() {
    let (sammy, _monitor, identifying) = paired_with_an_identifiable_monitor().await;

    let output = sammy.run(&["probe", "--explore", "--json"]);

    let reports: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let found = |method: &str| {
        reports[0]["explored"]["found"]
            .as_array()
            .and_then(|found| found.iter().find(|found| found["method"] == method))
            .cloned()
    };
    assert_eq!(
        (
            found("networkStatusControl").map(|found| found["answer"]["macAddress"].clone()),
            found("kvmSwitchControl").map(|found| found["unreadable"].clone()),
            output.status.code(),
            leaked(&output, &identifying)
        ),
        (
            Some(json!("string")),
            Some(json!(true)),
            Some(0),
            Vec::new()
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_identifying_values_are_ones_sammy_prints_elsewhere() {
    // Guards the two tests above: if `sammy` stopped printing these values
    // anywhere, a report without them would prove nothing.
    let (sammy, _monitor, identifying) = paired_with_an_identifiable_monitor().await;

    let listed = sammy.run(&["list", "--json"]);
    let input = sammy.run(&["input"]);

    assert_eq!(
        (
            leaked(&listed, &identifying).contains(&"6f1c2a9e-identifying"),
            stdout(&input).contains("Robins-MacBook"),
        ),
        (true, true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn exploring_lists_the_methods_that_exist_and_are_not_capabilities() {
    let (sammy, _monitor) = paired_with(Options {
        also_answers: vec![(
            "eyeSaverModeControl".to_owned(),
            json!({"eyeSaverMode": "Off"}),
        )],
        ..Options::default()
    })
    .await;

    let report = stdout(&sammy.run(&["probe", "--explore"]));

    let (_, explored) = report.split_once("Explored:").unwrap_or(("", ""));
    assert_eq!(
        (
            beside(explored, "eyeSaverModeControl").as_deref(),
            beside(explored, "artModeControl").as_deref(),
            beside(explored, "gammaControl"),
            beside(explored, "backlightControl"),
            // The monitor has it, but its name says it does something.
            beside(explored, "remoteKeyControl"),
        ),
        (
            Some(r#"{"eyeSaverMode": string}"#),
            Some("error -32002"),
            None,
            None,
            None,
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_report_does_not_explore_unless_asked() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let report = stdout(&sammy.run(&["probe", "--report"]));

    assert_eq!(
        (
            report.contains("Known methods:"),
            report.contains("Explored")
        ),
        (true, false)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_report_prints_json_when_asked() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["probe", "--report", "--json"]);

    let reports: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        (
            &reports[0]["model"],
            &reports[0]["known"][0],
            reports.as_array().map(Vec::len),
        ),
        (
            &json!("LS27C902PAUXUF"),
            &json!({"method": "backlightControl", "exists": true, "answer": {"backlight": "number"}}),
            Some(1),
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn exploring_changes_nothing_on_the_monitor() {
    let (sammy, monitor) = paired_with(Options::default()).await;
    let before = monitor.everything_reported();

    let output = sammy.run(&["probe", "--explore"]);

    assert_eq!(
        (
            output.status.code(),
            monitor.everything_reported(),
            monitor.fields_beyond_the_token()
        ),
        (Some(0), before, Vec::new())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_that_cannot_be_reported_is_not_named_either() {
    let sammy = Sammy::new();
    let start = async |name: &str, id: &str| {
        let monitor = FakeMonitor::start(Options {
            name: name.to_owned(),
            id: id.to_owned(),
            ..Options::default()
        })
        .await
        .unwrap();
        sammy.pair(&monitor);
        monitor
    };
    let answering = start("Kitchen", "uuid:kitchen-1").await;
    let silent = start("Robin's study", "uuid:study-2").await;
    let host = silent.host().to_owned();
    drop(silent);

    let output = sammy.run(&["probe", "--report"]);

    // What is said about the Monitor that is left out must be as fit to paste
    // as the report of the one that answered.
    let said = stderr(&output);
    let named: Vec<&str> = ["Kitchen", "Robin", "kitchen-1", "study-2", host.as_str()]
        .into_iter()
        .filter(|value| said.contains(value) || stdout(&output).contains(value))
        .collect();
    assert_eq!(
        (
            output.status.code(),
            stdout(&output).matches("SammyDeck probe report").count(),
            said.contains("left out"),
            named
        ),
        (Some(1), 1, true, Vec::new())
    );
    drop(answering);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_of_no_monitor_prints_nothing_to_paste() {
    let (sammy, monitor) = paired_with(Options::default()).await;
    drop(monitor);

    let output = sammy.run(&["probe", "--report"]);

    assert_eq!(
        (
            output.status.code(),
            stdout(&output),
            stderr(&output).contains("issues/new")
        ),
        (Some(1), String::new(), false)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_report_says_that_sharing_it_is_up_to_the_user() {
    let (sammy, _monitor) = paired_with(Options::default()).await;

    let output = sammy.run(&["probe", "--report"]);

    let advice = stderr(&output);
    assert_eq!(
        (
            advice.contains("Nothing was sent"),
            advice.contains("github.com/kaganmert/sammy-deck/issues/new"),
            stdout(&output).contains("github.com"),
        ),
        (true, true, false)
    );
}
