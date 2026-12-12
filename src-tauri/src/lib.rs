//! The SammyDeck app: an icon in the menu bar or system tray that opens the
//! Quick Panel and, from its menu, the Deck. Everything that decides something is in `sammy_deck_core`; this
//! crate puts it on the desktop and passes commands on.

mod deck;
mod panel;
mod placement;
mod settings;

use std::sync::Arc;

use sammy_deck_core::{Deck, PairingStore, QuickPanel, Settings};
use serde::{Deserialize, Serialize};
use specta::Type;
use specta_typescript::Typescript;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_specta::{Builder, Event, collect_commands, collect_events};

use crate::placement::Area;
use crate::settings::Language;

const ICON: &str = "sammydeck";
const OPEN_DECK: &str = "open-deck";
const QUIT: &str = "quit";

/// Where a range stands, with the two ends of its scale.
#[derive(Clone, Debug, Serialize, Type)]
pub struct Level {
    value: i32,
    min: i32,
    max: i32,
}

/// The Input a Monitor is showing, and the ones there are to choose from,
/// which is none until the Monitor has reported more than one.
#[derive(Clone, Debug, Serialize, Type)]
pub struct Inputs {
    showing: String,
    choices: Vec<String>,
}

/// What a card has for one Capability. Nothing if the Monitor does not have
/// it; a control without a value if it is Unavailable.
#[derive(Clone, Debug, Serialize, Type)]
pub struct Control<T> {
    exists: bool,
    value: Option<T>,
}

/// What a card shows of its Monitor.
#[derive(Clone, Debug, Serialize, Type)]
#[serde(tag = "is", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum State {
    /// Nothing yet: the Monitor is being asked for the first time.
    Asking,
    On {
        brightness: Control<Level>,
        volume: Control<Level>,
        mute: Control<bool>,
        input: Control<Inputs>,
        /// What turns the Monitor off. Its value says nothing more than that
        /// the Monitor is on.
        power: Control<bool>,
    },
    Off,
    Unreachable,
    PairingEnded,
    /// The Monitor could not be asked, for the reason given.
    Problem {
        reason: String,
    },
}

/// What the Quick Panel shows for one Monitor.
#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    monitor_id: String,
    name: String,
    state: State,
}

/// A range that has a slider on the card.
#[derive(Clone, Copy, Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Slider {
    Brightness,
    Volume,
}

/// What the Quick Panel shows, sent each time an open panel has asked the Monitors.
#[derive(Clone, Debug, Serialize, Type, Event)]
pub struct PanelShown {
    cards: Vec<Card>,
    /// Why there are no cards, when that is because the Pairings could not be read.
    problem: Option<String>,
}

impl From<sammy_deck_core::Level> for Level {
    fn from(level: sammy_deck_core::Level) -> Self {
        Self {
            value: clamped(level.value),
            min: clamped(level.min),
            max: clamped(level.max),
        }
    }
}

/// Every scale a Monitor has fits many times over; this only spares the
/// interface numbers JavaScript cannot hold.
fn clamped(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

impl From<sammy_deck_core::Inputs> for Inputs {
    fn from(inputs: sammy_deck_core::Inputs) -> Self {
        Self {
            showing: inputs.showing,
            choices: inputs.choices,
        }
    }
}

impl<T> Control<T> {
    /// The control the interface is told of, with its value put the way the
    /// interface takes it.
    fn of<C>(control: sammy_deck_core::Control<C>, told: impl FnOnce(C) -> T) -> Self {
        match control {
            sammy_deck_core::Control::Missing => Self {
                exists: false,
                value: None,
            },
            sammy_deck_core::Control::Unavailable => Self {
                exists: true,
                value: None,
            },
            sammy_deck_core::Control::At(value) => Self {
                exists: true,
                value: Some(told(value)),
            },
        }
    }
}

impl From<sammy_deck_core::State> for State {
    fn from(state: sammy_deck_core::State) -> Self {
        match state {
            sammy_deck_core::State::Asking => Self::Asking,
            sammy_deck_core::State::On(controls) => Self::On {
                brightness: Control::of(controls.brightness, Level::from),
                volume: Control::of(controls.volume, Level::from),
                mute: Control::of(controls.mute, |muted| muted),
                input: Control::of(controls.input, Inputs::from),
                power: Control::of(controls.power, |()| true),
            },
            sammy_deck_core::State::Off => Self::Off,
            sammy_deck_core::State::Unreachable => Self::Unreachable,
            sammy_deck_core::State::PairingEnded => Self::PairingEnded,
            sammy_deck_core::State::Problem(reason) => Self::Problem { reason },
        }
    }
}

impl From<sammy_deck_core::Card> for Card {
    fn from(card: sammy_deck_core::Card) -> Self {
        Self {
            monitor_id: card.monitor_id,
            name: card.name,
            state: State::from(card.state),
        }
    }
}

impl From<Slider> for sammy_deck_core::Slider {
    fn from(slider: Slider) -> Self {
        match slider {
            Slider::Brightness => Self::Brightness,
            Slider::Volume => Self::Volume,
        }
    }
}

impl From<sammy_deck_core::Result<Vec<sammy_deck_core::Card>>> for PanelShown {
    fn from(cards: sammy_deck_core::Result<Vec<sammy_deck_core::Card>>) -> Self {
        match cards {
            Ok(cards) => Self {
                cards: cards.into_iter().map(Card::from).collect(),
                problem: None,
            },
            Err(problem) => Self {
                cards: Vec::new(),
                problem: Some(problem.to_string()),
            },
        }
    }
}

/// The Quick Panel, as a command is handed it.
type Panel<'a> = tauri::State<'a, Arc<QuickPanel>>;

/// Moves a range of a Monitor to where its slider was dragged. Answers with
/// what the Monitor reported, or nothing when a later position took this one's
/// place before it was sent.
#[tauri::command]
async fn slide(
    quick_panel: Panel<'_>,
    monitor_id: String,
    slider: Slider,
    position: i32,
) -> Result<Option<Level>, String> {
    quick_panel
        .slide(&monitor_id, slider.into(), i64::from(position))
        .await
        .map(|answered| answered.map(Level::from))
        .map_err(|problem| problem.to_string())
}

/// Mutes a Monitor's sound, or lets it sound again. Answers with what the
/// Monitor's card shows then.
#[tauri::command]
async fn mute(quick_panel: Panel<'_>, monitor_id: String, muted: bool) -> Result<Card, String> {
    shown(quick_panel.mute(&monitor_id, muted).await)
}

/// Turns a Monitor on, or off. Answers with what the Monitor's card shows then.
#[tauri::command]
async fn turn(quick_panel: Panel<'_>, monitor_id: String, on: bool) -> Result<Card, String> {
    shown(quick_panel.turn(&monitor_id, on).await)
}

/// Makes a Monitor show another Input. Answers with what the Monitor's card
/// shows then.
#[tauri::command]
async fn show_input(
    quick_panel: Panel<'_>,
    monitor_id: String,
    input: String,
) -> Result<Card, String> {
    shown(quick_panel.show_input(&monitor_id, &input).await)
}

/// A card as the interface is told of it, or why there is none.
fn shown(card: sammy_deck_core::Result<sammy_deck_core::Card>) -> Result<Card, String> {
    card.map(Card::from).map_err(|problem| problem.to_string())
}

/// Closes the Quick Panel.
#[tauri::command]
fn close_panel(app: AppHandle) {
    panel::close(&app);
}

/// Makes the Quick Panel's window as tall as its content, in logical pixels.
#[tauri::command]
fn fit_panel(app: AppHandle, height: f64) {
    panel::fit(&app, height);
}

/// Every command and event exposed to the frontend. Register new ones here.
fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            slide,
            mute,
            turn,
            show_input,
            close_panel,
            fit_panel,
            deck::open_deck,
            deck::paired_monitors,
            deck::find_monitors,
            deck::pair_with,
            deck::pair_at,
            deck::pair_again,
            deck::forget,
            settings::language,
            settings::language_choice,
            settings::choose_language,
            settings::launches_at_login,
            settings::launch_at_login
        ])
        .events(collect_events![
            PanelShown,
            deck::DeckOpened,
            settings::LanguageChanged
        ])
}

/// Writes the typed TypeScript client for the commands to `src/bindings.ts`.
fn export_bindings(builder: &Builder<tauri::Wry>) {
    builder
        .export(
            Typescript::default(),
            concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts"),
        )
        .expect("failed to export TypeScript bindings");
}

/// The icon's menu, in `language`.
fn menu(app: &AppHandle, language: Language) -> tauri::Result<Menu<tauri::Wry>> {
    let open_deck = MenuItemBuilder::with_id(OPEN_DECK, language.open_deck()).build(app)?;
    let quit = MenuItemBuilder::with_id(QUIT, language.quit()).build(app)?;
    MenuBuilder::new(app)
        .item(&open_deck)
        .separator()
        .item(&quit)
        .build()
}

/// Puts the icon's menu in `language`.
fn translate_menu(app: &AppHandle, language: Language) {
    // A menu that cannot be made anew stays in the language it was in.
    if let (Some(icon), Ok(menu)) = (app.tray_by_id(ICON), menu(app, language)) {
        let _ = icon.set_menu(Some(menu));
    }
}

/// The menu bar or system tray icon: a click opens the Quick Panel, a right
/// click opens a menu.
fn add_icon(app: &AppHandle, language: Language) -> tauri::Result<()> {
    let menu = menu(app, language)?;
    // macOS recolours a template to suit the menu bar. Elsewhere the mark would
    // be black on whatever the tray is, so the app's own icon stands in.
    #[cfg(target_os = "macos")]
    let icon =
        TrayIconBuilder::with_id(ICON).icon_templated(tauri::include_image!("icons/tray.png"));
    #[cfg(not(target_os = "macos"))]
    let icon = TrayIconBuilder::with_id(ICON).icon(tauri::include_image!("icons/32x32.png"));
    icon.tooltip("SammyDeck")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if event.id() == OPEN_DECK {
                deck::open(app, deck::Page::AsItWas);
            } else if event.id() == QUIT {
                app.exit(0);
            }
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Down,
                ..
            } = event
            {
                let app = icon.app_handle();
                let scale = app
                    .primary_monitor()
                    .ok()
                    .flatten()
                    .map_or(1.0, |display| display.scale_factor());
                let position = rect.position.to_physical::<f64>(scale);
                let size = rect.size.to_physical::<f64>(scale);
                panel::toggle(
                    app,
                    Area {
                        x: position.x,
                        y: position.y,
                        width: size.width,
                        height: size.height,
                    },
                );
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&builder);

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            // In the menu bar only: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                app.handle().plugin(tauri_nspanel::init())?;
            }
            app.manage(Arc::new(QuickPanel::new(PairingStore::open_default()?)));
            let settings = Arc::new(Settings::open_default(settings::login_item(app.handle()))?);
            settings.renew_launch_at_login();
            // The Deck's own way to the same Pairings. What it changes there,
            // the Quick Panel finds the next time it looks.
            let deck = Deck::new(
                PairingStore::open_default()?,
                settings.clone(),
                deck::PAIRING_WAIT,
            );
            let launched_at_login = std::env::args().any(|said| said == settings::AT_LOGIN);
            let opens_deck = deck.opens_at_launch(launched_at_login);
            let language = settings::interface_language(&settings);
            app.manage(settings);
            app.manage(deck);
            panel::create(app.handle())?;
            deck::create(app.handle())?;
            add_icon(app.handle(), language)?;
            if opens_deck {
                deck::open(app.handle(), deck::Page::AddMonitor);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pnpm bindings` runs this to regenerate `src/bindings.ts` without starting the app.
    #[test]
    fn export_typescript_bindings() {
        export_bindings(&specta_builder());
    }
}
