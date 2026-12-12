//! What the Quick Panel shows and does, against fake Monitors that answer the
//! way a ViewFinity S9 was observed to.

use std::sync::Arc;
use std::time::Duration;

use sammy_deck_core::{
    Address, Card, Discovery, Error, Level, PairingStore, QuickPanel, SecretsFile,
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

fn brightness(value: i64) -> Option<Level> {
    Some(Level {
        value,
        min: 0,
        max: 50,
    })
}

#[tokio::test]
async fn the_panel_has_a_card_for_each_paired_monitor_with_its_name_and_brightness() {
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
            Card {
                monitor_id: "uuid:desk".to_owned(),
                name: "Desk".to_owned(),
                brightness: brightness(25),
                asking: false,
            },
            Card {
                monitor_id: "uuid:shelf".to_owned(),
                name: "Shelf".to_owned(),
                brightness: brightness(40),
                asking: false,
            },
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
async fn a_monitor_that_does_not_answer_keeps_its_card_without_a_brightness() {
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
            Card {
                monitor_id: "uuid:desk".to_owned(),
                name: "Desk".to_owned(),
                brightness: brightness(25),
                asking: false,
            },
            Card {
                monitor_id: "uuid:shelf".to_owned(),
                name: "Shelf".to_owned(),
                brightness: None,
                asking: false,
            },
        ]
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

    let answered = panel.slide_brightness("uuid:desk", 31).await.unwrap();

    assert_eq!(answered, brightness(31));
    assert_eq!(desk.brightness(), 31);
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
        panel.slide_brightness("uuid:desk", 10),
        panel.slide_brightness("uuid:desk", 20),
        panel.slide_brightness("uuid:desk", 30),
        panel.slide_brightness("uuid:desk", 40),
    );

    assert_eq!(desk.written("backlight"), vec![json!(10), json!(40)]);
    assert_eq!(
        (
            answered.0.unwrap(),
            answered.1.unwrap(),
            answered.2.unwrap(),
            answered.3.unwrap()
        ),
        (brightness(10), None, None, brightness(40))
    );
}

#[tokio::test]
async fn cards_asked_for_before_the_slider_moved_do_not_bring_the_old_brightness_back() {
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
    let panel = QuickPanel::new(store);
    // The cards wait for the slow Monitor, long after the quick one said 25.
    shelf.answer_after(Duration::from_millis(400));

    let (cards, answered) = tokio::join!(panel.cards(), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        panel.slide_brightness("uuid:desk", 31).await
    });

    assert_eq!(answered.unwrap(), brightness(31));
    assert_eq!(cards.unwrap()[0].brightness, brightness(31));
}

#[tokio::test]
async fn sliding_a_monitor_that_is_not_paired_fails() {
    let dir = TempDir::new().unwrap();
    let panel = QuickPanel::new(store_in(&dir));

    let outcome = panel.slide_brightness("uuid:nobody", 10).await;

    assert!(matches!(outcome, Err(Error::NotPaired)));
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

/// What the panel shows once the first Monitor in it has answered.
async fn next_answered(shown: &mut UnboundedReceiver<Vec<Card>>) -> Vec<Card> {
    let mut cards = next(shown).await;
    while cards[0].asking {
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

    let asking = |id: &str, name: &str| Card {
        monitor_id: id.to_owned(),
        name: name.to_owned(),
        brightness: None,
        asking: true,
    };
    assert_eq!(
        at_once,
        vec![asking("uuid:desk", "Desk"), asking("uuid:shelf", "Shelf")]
    );
    assert_eq!(
        when_one_answered,
        vec![
            Card {
                monitor_id: "uuid:desk".to_owned(),
                name: "Desk".to_owned(),
                brightness: brightness(25),
                asking: false,
            },
            asking("uuid:shelf", "Shelf"),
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
    while later[0].brightness == brightness(25) {
        later = next(&mut shown).await;
    }
    panel.close();
    open.await.unwrap();

    assert_eq!(at_first[0].brightness, brightness(25));
    assert_eq!(later[0].brightness, brightness(33));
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
