//! What the Quick Panel shows and does, against fake Monitors that answer the
//! way a ViewFinity S9 was observed to.

use std::sync::Arc;
use std::time::Duration;

use sammy_deck_core::{
    Address, Card, Control, Controls, Discovery, Error, Inputs, Level, PairingStore, QuickPanel,
    SecretsFile, Slider, State,
};
use sammy_deck_fake_monitor::{FakeMonitor, Options, unused_mdns_port};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::task::JoinHandle;

const WAIT: Duration = Duration::from_secs(5);

fn store_in(dir: &TempDir) -> PairingStore {
    PairingStore::new(
        dir.path(),
        Box::new(SecretsFile::new(dir.path().join("secrets.json"))),
    )
    .with_discovery(Discovery::new().mdns_port(unused_mdns_port()))
}

async fn pair(store: &PairingStore, monitor: &FakeMonitor) {
    let address = Address {
        host: monitor.host().to_owned(),
        ip_control_port: monitor.ip_control_port(),
        device_info_port: monitor.device_info_port(),
    };
    store.pair(address, WAIT).await.unwrap();
}

fn monitor_named(name: &str, id: &str, brightness: u8) -> Options {
    Options {
        id: id.to_owned(),
        name: name.to_owned(),
        brightness,
        ..Options::default()
    }
}

/// A fake Monitor called Desk, paired, and the panel that has its card.
async fn desk_with(options: Options) -> (FakeMonitor, TempDir, QuickPanel) {
    let desk = FakeMonitor::start(Options {
        id: "uuid:desk".to_owned(),
        name: "Desk".to_owned(),
        ..options
    })
    .await
    .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    (desk, dir, QuickPanel::new(store))
}

async fn desk() -> (FakeMonitor, TempDir, QuickPanel) {
    desk_with(Options::default()).await
}

/// A Brightness the Monitor reports, on its scale of 0 to 50.
fn brightness(value: i64) -> Control<Level> {
    Control::At(Level {
        value,
        min: 0,
        max: 50,
    })
}

/// A volume the Monitor reports, on its scale of 0 to 100.
fn volume(value: i64) -> Control<Level> {
    Control::At(Level {
        value,
        min: 0,
        max: 100,
    })
}

fn input(showing: &str, choices: &[&str]) -> Control<Inputs> {
    Control::At(Inputs {
        showing: showing.to_owned(),
        choices: choices.iter().map(|&input| input.to_owned()).collect(),
    })
}

/// What a fake Monitor is at when nothing has been changed on it.
fn as_it_starts(brightness_at: i64) -> State {
    State::On(Controls {
        brightness: brightness(brightness_at),
        volume: volume(15),
        mute: Control::At(false),
        input: input("Display Port", &[]),
        power: Control::At(()),
    })
}

fn card(id: &str, name: &str, state: State) -> Card {
    Card {
        monitor_id: id.to_owned(),
        name: name.to_owned(),
        state,
    }
}

/// The controls on the card of a Monitor that is on.
fn controls(card: &Card) -> &Controls {
    match &card.state {
        State::On(controls) => controls,
        other => panic!("{} is not on: {other:?}", card.name),
    }
}

#[tokio::test]
async fn the_panel_has_a_card_for_each_paired_monitor_with_its_name_and_what_it_is_at() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(monitor_named("Shelf", "uuid:shelf", 40))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &shelf).await;
    pair(&store, &desk).await;

    let cards = QuickPanel::new(store).cards().await.unwrap();

    assert_eq!(
        cards,
        vec![
            card("uuid:desk", "Desk", as_it_starts(25)),
            card("uuid:shelf", "Shelf", as_it_starts(40)),
        ]
    );
}

#[tokio::test]
async fn with_no_paired_monitor_the_panel_has_no_cards() {
    let dir = TempDir::new().unwrap();

    let cards = QuickPanel::new(store_in(&dir)).cards().await.unwrap();

    assert_eq!(cards, Vec::new());
}

#[tokio::test]
async fn the_card_of_a_monitor_that_is_off_says_only_that() {
    let (desk, _dir, panel) = desk().await;
    desk.set_reported("power", json!("powerOff"));
    let asked_before = desk.ip_control_requests();

    let cards = panel.cards().await.unwrap();

    assert_eq!(cards, vec![card("uuid:desk", "Desk", State::Off)]);
    // Whether it is on is all it was asked.
    assert_eq!(desk.ip_control_requests() - asked_before, 1);
}

#[tokio::test]
async fn the_card_of_a_monitor_that_does_not_answer_says_it_is_unreachable() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(monitor_named("Shelf", "uuid:shelf", 40))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    pair(&store, &shelf).await;
    drop(shelf);

    let cards = QuickPanel::new(store).cards().await.unwrap();

    assert_eq!(
        cards,
        vec![
            card("uuid:desk", "Desk", as_it_starts(25)),
            card("uuid:shelf", "Shelf", State::Unreachable),
        ]
    );
}

#[tokio::test]
async fn the_card_of_a_monitor_that_ended_the_pairing_says_so() {
    let (desk, _dir, panel) = desk().await;
    desk.revoke_pairing();

    let cards = panel.cards().await.unwrap();

    assert_eq!(cards, vec![card("uuid:desk", "Desk", State::PairingEnded)]);
}

#[tokio::test]
async fn a_capability_the_monitor_does_not_have_has_no_control_on_its_card() {
    let (_desk, _dir, panel) = desk_with(Options {
        missing: vec![
            "directVolumeControl".to_owned(),
            "muteControl".to_owned(),
            "powerControl".to_owned(),
        ],
        ..Options::default()
    })
    .await;

    let cards = panel.cards().await.unwrap();

    assert_eq!(
        cards[0].state,
        State::On(Controls {
            brightness: brightness(25),
            volume: Control::Missing,
            mute: Control::Missing,
            input: input("Display Port", &[]),
            power: Control::Missing,
        })
    );
}

#[tokio::test]
async fn a_capability_that_is_unavailable_keeps_its_control_without_a_value() {
    let (desk, _dir, panel) = desk().await;
    for method in [
        "backlightControl",
        "muteControl",
        "inputSourceControl",
        "powerControl",
    ] {
        desk.refuse(method);
    }

    let cards = panel.cards().await.unwrap();

    assert_eq!(
        cards[0].state,
        State::On(Controls {
            brightness: Control::Unavailable,
            volume: volume(15),
            mute: Control::Unavailable,
            input: Control::Unavailable,
            power: Control::Unavailable,
        })
    );
}

#[tokio::test]
async fn sliding_changes_the_monitors_brightness_and_tells_what_the_monitor_answered() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    let panel = QuickPanel::new(store);

    let answered = panel
        .slide("uuid:desk", Slider::Brightness, 31)
        .await
        .unwrap();

    assert_eq!(answered, level_of(brightness(31)));
    assert_eq!(desk.brightness(), 31);
}

#[tokio::test]
async fn sliding_the_volume_changes_it_and_tells_what_the_monitor_answered() {
    let (desk, _dir, panel) = desk().await;

    let answered = panel.slide("uuid:desk", Slider::Volume, 40).await.unwrap();

    assert_eq!(answered, level_of(volume(40)));
    assert_eq!(desk.reported("volume"), json!(40));
}

#[tokio::test]
async fn muting_silences_the_monitor_and_leaves_its_volume() {
    let (desk, _dir, panel) = desk().await;

    let card = panel.mute("uuid:desk", true).await.unwrap();

    assert_eq!(desk.reported("mute"), json!("muteOn"));
    assert_eq!(
        (&controls(&card).mute, &controls(&card).volume),
        (&Control::At(true), &volume(15))
    );
}

#[tokio::test]
async fn turning_a_monitor_off_leaves_a_card_that_says_only_that() {
    let (desk, _dir, panel) = desk().await;

    let card_then = panel.turn("uuid:desk", false).await.unwrap();

    assert_eq!(desk.reported("power"), json!("powerOff"));
    assert_eq!(card_then, card("uuid:desk", "Desk", State::Off));
}

#[tokio::test]
async fn turning_a_monitor_on_brings_its_controls_back() {
    let (desk, _dir, panel) = desk().await;
    desk.set_reported("power", json!("powerOff"));
    panel.cards().await.unwrap();

    let card_then = panel.turn("uuid:desk", true).await.unwrap();

    assert_eq!(desk.reported("power"), json!("powerOn"));
    assert_eq!(card_then, card("uuid:desk", "Desk", as_it_starts(25)));
}

#[tokio::test]
async fn the_input_is_only_shown_until_the_monitor_has_reported_another_and_can_then_be_chosen() {
    let (desk, _dir, panel) = desk().await;
    let at_first = panel.cards().await.unwrap();
    // Somebody picks another Input with the remote control.
    desk.set_reported("inputSource", json!("HDMI1"));
    let after_the_remote = panel.cards().await.unwrap();

    let back = panel.show_input("uuid:desk", "Display Port").await.unwrap();

    assert_eq!(controls(&at_first[0]).input, input("Display Port", &[]));
    assert_eq!(
        controls(&after_the_remote[0]).input,
        input("HDMI1", &["Display Port", "HDMI1"])
    );
    assert_eq!(desk.reported("inputSource"), json!("Display Port"));
    assert_eq!(
        controls(&back).input,
        input("Display Port", &["Display Port", "HDMI1"])
    );
}

#[tokio::test]
async fn an_input_the_monitor_refuses_fails_and_the_card_stays_as_it_was() {
    let (desk, _dir, panel) = desk().await;
    let before = panel.cards().await.unwrap();

    let outcome = panel.show_input("uuid:desk", "Thunderbolt").await;

    assert!(matches!(outcome, Err(Error::Refused { .. })));
    assert_eq!(desk.reported("inputSource"), json!("Display Port"));
    assert_eq!(panel.cards().await.unwrap(), before);
}

#[tokio::test]
async fn while_one_change_is_on_its_way_only_the_latest_position_is_sent_next() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    let panel = QuickPanel::new(store);
    desk.answer_after(Duration::from_millis(150));

    // Polled in this order, so the slider passes through 10, 20 and 30 on its
    // way to 40 while the Monitor is still busy with 10.
    let answered = tokio::join!(
        panel.slide("uuid:desk", Slider::Brightness, 10),
        panel.slide("uuid:desk", Slider::Brightness, 20),
        panel.slide("uuid:desk", Slider::Brightness, 30),
        panel.slide("uuid:desk", Slider::Brightness, 40),
    );

    assert_eq!(desk.written("backlight"), vec![json!(10), json!(40)]);
    assert_eq!(
        (
            answered.0.unwrap(),
            answered.1.unwrap(),
            answered.2.unwrap(),
            answered.3.unwrap()
        ),
        (
            level_of(brightness(10)),
            None,
            None,
            level_of(brightness(40))
        )
    );
}

#[tokio::test]
async fn a_brightness_read_before_the_slider_moved_does_not_come_back_after_it() {
    let (desk, _dir, panel) = desk().await;
    panel.cards().await.unwrap();
    // Asking the Monitor everything now takes half a second: its Brightness is
    // read 200 ms in, and what was asked last is answered 300 ms after that.
    desk.answer_after(Duration::from_millis(100));

    let (cards, answered) = tokio::join!(panel.cards(), async {
        // After the Brightness was read as 25, and answered before the asking ends.
        tokio::time::sleep(Duration::from_millis(250)).await;
        panel.slide("uuid:desk", Slider::Brightness, 31).await
    });

    assert_eq!(answered.unwrap(), level_of(brightness(31)));
    assert_eq!(controls(&cards.unwrap()[0]).brightness, brightness(31));
}

#[tokio::test]
async fn sliding_a_monitor_that_is_not_paired_fails() {
    let dir = TempDir::new().unwrap();
    let panel = QuickPanel::new(store_in(&dir));

    let outcome = panel.slide("uuid:nobody", Slider::Brightness, 10).await;

    assert!(matches!(outcome, Err(Error::NotPaired)));
}

/// What a slider is told the Monitor answered.
fn level_of(control: Control<Level>) -> Option<Level> {
    match control {
        Control::At(level) => Some(level),
        Control::Missing | Control::Unavailable => None,
    }
}

/// Opens `panel`, reading every 40 ms, and hands back everything it shows.
fn opened(panel: &Arc<QuickPanel>) -> (JoinHandle<()>, UnboundedReceiver<Vec<Card>>) {
    let (show, shown) = unbounded_channel();
    let opening = panel.open();
    let panel = Arc::clone(panel);
    let open = tokio::spawn(async move {
        panel
            .show_while_open(opening, Duration::from_millis(40), move |cards| {
                let _ = show.send(cards.unwrap());
            })
            .await;
    });
    (open, shown)
}

async fn next(shown: &mut UnboundedReceiver<Vec<Card>>) -> Vec<Card> {
    tokio::time::timeout(WAIT, shown.recv())
        .await
        .expect("the panel showed nothing in time")
        .expect("the panel was closed")
}

/// The first thing the panel shows that `is_it` holds for. Gives up after a
/// while, so that a panel that never shows it fails the test.
async fn next_that(
    shown: &mut UnboundedReceiver<Vec<Card>>,
    is_it: impl Fn(&[Card]) -> bool,
) -> Vec<Card> {
    let looking = async {
        loop {
            let cards = next(shown).await;
            if is_it(&cards) {
                return cards;
            }
        }
    };
    tokio::time::timeout(WAIT * 4, looking)
        .await
        .expect("the panel never showed what was waited for")
}

/// What the panel shows once the first Monitor in it has answered.
async fn next_answered(shown: &mut UnboundedReceiver<Vec<Card>>) -> Vec<Card> {
    let mut cards = next(shown).await;
    while cards[0].state == State::Asking {
        cards = next(shown).await;
    }
    cards
}

#[tokio::test]
async fn an_opened_panel_shows_every_card_at_once_and_each_brightness_as_its_monitor_answers() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let shelf = FakeMonitor::start(monitor_named("Shelf", "uuid:shelf", 40))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    pair(&store, &shelf).await;
    let panel = Arc::new(QuickPanel::new(store));
    shelf.answer_after(Duration::from_millis(400));

    let (open, mut shown) = opened(&panel);
    let at_once = next(&mut shown).await;
    let when_one_answered = next(&mut shown).await;
    panel.close();
    open.await.unwrap();

    assert_eq!(
        at_once,
        vec![
            card("uuid:desk", "Desk", State::Asking),
            card("uuid:shelf", "Shelf", State::Asking),
        ]
    );
    assert_eq!(
        when_one_answered,
        vec![
            card("uuid:desk", "Desk", as_it_starts(25)),
            card("uuid:shelf", "Shelf", State::Asking),
        ]
    );
}

#[tokio::test]
async fn a_panel_closed_before_it_began_to_show_asks_nothing() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    let panel = QuickPanel::new(store);
    let asked_before = desk.ip_control_requests();

    let opening = panel.open();
    panel.close();
    let mut shown = 0;
    tokio::time::timeout(
        WAIT,
        panel.show_while_open(opening, Duration::from_millis(40), |_| shown += 1),
    )
    .await
    .expect("the panel went on showing after it was closed");

    assert_eq!(shown, 0);
    assert_eq!(desk.ip_control_requests(), asked_before);
}

#[tokio::test]
async fn an_open_panel_shows_a_brightness_that_was_changed_elsewhere() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    let panel = Arc::new(QuickPanel::new(store));

    let (open, mut shown) = opened(&panel);
    let at_first = next_answered(&mut shown).await;
    desk.set_brightness(33);
    let mut later = next(&mut shown).await;
    while controls(&later[0]).brightness == brightness(25) {
        later = next(&mut shown).await;
    }
    panel.close();
    open.await.unwrap();

    assert_eq!(controls(&at_first[0]).brightness, brightness(25));
    assert_eq!(controls(&later[0]).brightness, brightness(33));
}

#[tokio::test]
async fn an_open_panel_shows_the_controls_again_once_the_monitor_says_it_is_on() {
    let (desk, _dir, panel) = desk().await;
    let panel = Arc::new(panel);
    desk.set_reported("power", json!("powerOff"));

    let (open, mut shown) = opened(&panel);
    let while_off = next_answered(&mut shown).await;
    // Somebody turns it on with the remote control.
    desk.set_reported("power", json!("powerOn"));
    let mut later = next(&mut shown).await;
    while later[0].state == State::Off {
        later = next(&mut shown).await;
    }
    panel.close();
    open.await.unwrap();

    assert_eq!(while_off, vec![card("uuid:desk", "Desk", State::Off)]);
    assert_eq!(later, vec![card("uuid:desk", "Desk", as_it_starts(25))]);
}

#[tokio::test]
async fn an_open_panel_gains_a_card_when_a_monitor_is_paired_and_loses_it_when_it_is_forgotten() {
    let (_desk, dir, panel) = desk().await;
    let panel = Arc::new(panel);
    let shelf = FakeMonitor::start(monitor_named("Shelf", "uuid:shelf", 40))
        .await
        .unwrap();
    // The Deck pairs and forgets through a store of its own, on the same files.
    let decks_store = store_in(&dir);

    let (open, mut shown) = opened(&panel);
    let before = next_answered(&mut shown).await;
    pair(&decks_store, &shelf).await;
    let with_shelf = next_that(&mut shown, |cards| {
        cards.len() == 2 && cards[1].state != State::Asking
    })
    .await;
    decks_store.forget("uuid:shelf").unwrap();
    let without_shelf = next_that(&mut shown, |cards| cards.len() == 1).await;
    panel.close();
    open.await.unwrap();

    let desk_only = vec![card("uuid:desk", "Desk", as_it_starts(25))];
    assert_eq!(before, desk_only);
    assert_eq!(
        with_shelf,
        vec![
            card("uuid:desk", "Desk", as_it_starts(25)),
            card("uuid:shelf", "Shelf", as_it_starts(40)),
        ]
    );
    assert_eq!(without_shelf, desk_only);
}

#[tokio::test]
async fn a_closed_panel_asks_nothing_of_the_monitor() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    let panel = Arc::new(QuickPanel::new(store));

    let (open, mut shown) = opened(&panel);
    next_answered(&mut shown).await;
    panel.close();
    open.await.unwrap();
    let asked_while_open = desk.ip_control_requests();
    tokio::time::sleep(Duration::from_millis(200)).await;

    assert_eq!(desk.ip_control_requests(), asked_while_open);
}

#[tokio::test]
async fn opening_the_panel_again_takes_the_place_of_the_earlier_opening() {
    let desk = FakeMonitor::start(monitor_named("Desk", "uuid:desk", 25))
        .await
        .unwrap();
    let dir = TempDir::new().unwrap();
    let store = store_in(&dir);
    pair(&store, &desk).await;
    let panel = Arc::new(QuickPanel::new(store));

    let (earlier, mut shown_earlier) = opened(&panel);
    next(&mut shown_earlier).await;
    let (again, mut shown_again) = opened(&panel);
    next(&mut shown_again).await;

    // Ends on its own, without the panel being closed.
    tokio::time::timeout(WAIT, earlier).await.unwrap().unwrap();
    panel.close();
    again.await.unwrap();
}
