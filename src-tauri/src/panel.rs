//! The Quick Panel's window: where it is, when it shows, and what keeps it up to date.
//!
//! What the panel shows and does is decided in `sammy_deck_core::QuickPanel`.
//! This only puts that on the desktop.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sammy_deck_core::QuickPanel;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};
use tauri_specta::Event;

use crate::PanelShown;
use crate::placement::{Area, beside_icon, display_of};

const LABEL: &str = "panel";
/// In logical pixels.
const WIDTH: f64 = 320.0;
/// The height until the interface has said how tall its content is.
const FIRST_HEIGHT: f64 = 120.0;
/// Between the panel and the icon, and between the panel and the Display's edges.
/// In logical pixels.
const GAP: f64 = 6.0;
/// How often an open panel asks the Monitors again.
const EVERY: Duration = Duration::from_secs(3);
/// A click on the icon while the panel is open takes the focus away, which
/// closes the panel, and then arrives as a click. Within this long after
/// closing, that click must not open the panel again.
const JUST_NOW: Duration = Duration::from_millis(300);

/// What the window remembers between one event and the next.
#[derive(Default)]
pub struct Shell {
    /// Where the icon was when it was last clicked.
    icon: Mutex<Option<Area>>,
    /// How tall the interface last said its content is, in logical pixels.
    height: Mutex<Option<f64>>,
    closed_at: Mutex<Option<Instant>>,
}

/// Creates the panel's window, hidden.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Shell::default());
    platform::create(app)
}

/// Opens the panel at the icon, or closes it if it is open.
pub fn toggle(app: &AppHandle, icon: Area) {
    let shell = app.state::<Shell>();
    *lock(&shell.icon) = Some(icon);
    if platform::is_visible(app) {
        close(app);
        return;
    }
    let closed_just_now = lock(&shell.closed_at).is_some_and(|at| at.elapsed() < JUST_NOW);
    if closed_just_now {
        return;
    }
    place(app);
    platform::show(app);

    let quick_panel = Arc::clone(&app.state::<Arc<QuickPanel>>());
    // Opened here and not in the task, so that a close that comes before the
    // task has started still ends it.
    let opening = quick_panel.open();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        quick_panel
            .show_while_open(opening, EVERY, |cards| {
                // Nobody is listening if the window is gone, and then there is
                // nobody to tell.
                let _ = PanelShown::from(cards).emit(&app);
            })
            .await;
    });
}

/// Closes the panel. Nothing is asked of any Monitor from here on.
pub fn close(app: &AppHandle) {
    // Whatever became of the window, the Monitors are left alone.
    app.state::<Arc<QuickPanel>>().close();
    if !platform::is_visible(app) {
        return;
    }
    platform::hide(app);
    *lock(&app.state::<Shell>().closed_at) = Some(Instant::now());
}

/// Makes the window as tall as its content, in logical pixels.
pub fn fit(app: &AppHandle, height: f64) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let height = height.ceil();
    *lock(&app.state::<Shell>().height) = Some(height);
    // A window that cannot be resized keeps the size it has, which still shows
    // the panel.
    let _ = window.set_size(LogicalSize::new(WIDTH, height));
    place(app);
}

/// Moves the window next to the icon, on the display the icon is on.
fn place(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let Some(icon) = *lock(&app.state::<Shell>().icon) else {
        return;
    };
    let height = lock(&app.state::<Shell>().height).unwrap_or(FIRST_HEIGHT);
    let Some((x, y)) = beside(&window, icon, height) else {
        return;
    };
    // A window that cannot be moved stays where it is, which still shows the panel.
    let _ = window.set_position(LogicalPosition::new(x, y));
}

/// Where a panel `height` logical pixels tall goes, in logical pixels.
fn beside(window: &WebviewWindow, icon: Area, height: f64) -> Option<(f64, f64)> {
    // Not `monitor_from_point`: with several Displays it was seen to answer
    // with another Display than the one the point is on.
    let displays = window.available_monitors().ok()?;
    let areas: Vec<Area> = displays
        .iter()
        .map(|display| Area {
            x: f64::from(display.position().x),
            y: f64::from(display.position().y),
            width: f64::from(display.size().width),
            height: f64::from(display.size().height),
        })
        .collect();
    let display = match display_of(icon, &areas) {
        Some(index) => displays.into_iter().nth(index)?,
        None => window.primary_monitor().ok().flatten()?,
    };
    let work_area = display.work_area();
    let usable = Area {
        x: f64::from(work_area.position.x),
        y: f64::from(work_area.position.y),
        width: f64::from(work_area.size.width),
        height: f64::from(work_area.size.height),
    };
    // The size the window is about to have on the Display it is going to, which
    // is not always the size it has now.
    let scale = display.scale_factor();
    let (x, y) = beside_icon(icon, WIDTH * scale, height * scale, usable, GAP * scale);
    // Said in logical pixels, which mean the same on every Display. Physical
    // ones would be read at the scale of the Display the window is on now.
    Some((x / scale, y / scale))
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A panel in the macOS sense: it does not take the front app's place, and it
/// opens over an app that fills the Display.
#[cfg(target_os = "macos")]
#[allow(
    clippy::unused_unit,
    reason = "`panel_event!` wants the return type of every event written out"
)]
mod platform {
    use tauri::window::{Effect, EffectState, EffectsBuilder};
    use tauri::{AppHandle, LogicalSize, Manager, Size, Webview, WebviewUrl};
    use tauri_nspanel::{
        CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask, tauri_panel,
    };

    use super::{FIRST_HEIGHT, LABEL, WIDTH};

    const CORNER_RADIUS: f64 = 14.0;

    tauri_panel! {
        panel!(QuickPanelWindow {
            config: {
                can_become_key_window: true,
                can_become_main_window: false,
                is_floating_panel: true
            }
        })

        panel_event!(QuickPanelEvents {
            window_did_resign_key(notification: &NSNotification) -> ()
        })
    }

    pub fn create(app: &AppHandle) -> tauri::Result<()> {
        let panel = PanelBuilder::<_, QuickPanelWindow>::new(app, LABEL)
            .url(WebviewUrl::App("index.html".into()))
            .size(Size::Logical(LogicalSize::new(WIDTH, FIRST_HEIGHT)))
            .with_window(|window| {
                window
                    .decorations(false)
                    .transparent(true)
                    .visible(false)
                    .resizable(false)
                    .skip_taskbar(true)
                    .effects(
                        EffectsBuilder::new()
                            .effect(Effect::Popover)
                            .state(EffectState::Active)
                            .radius(CORNER_RADIUS)
                            .build(),
                    )
            })
            .no_activate(true)
            .style_mask(StyleMask::empty().nonactivating_panel())
            .level(PanelLevel::PopUpMenu)
            .collection_behavior(
                CollectionBehavior::new()
                    .can_join_all_spaces()
                    .full_screen_auxiliary(),
            )
            .hides_on_deactivate(false)
            .has_shadow(true)
            .transparent(true)
            .corner_radius(CORNER_RADIUS)
            .build()?;

        // A click anywhere else, or another app coming to the front, takes
        // the key window away from the panel.
        let events = QuickPanelEvents::new();
        let handle = app.clone();
        events.window_did_resign_key(move |_| super::close(&handle));
        panel.set_event_handler(Some(events.as_ref()));
        Ok(())
    }

    pub fn is_visible(app: &AppHandle) -> bool {
        app.get_webview_panel(LABEL)
            .is_ok_and(|panel| panel.is_visible())
    }

    pub fn show(app: &AppHandle) {
        if let Ok(panel) = app.get_webview_panel(LABEL) {
            panel.show_and_make_key();
            // The keys go to the interface, which is what closes on Esc. A
            // panel whose interface cannot take them still closes on a click
            // elsewhere.
            //
            // The window is asked of Tauri, never of the panel: the panel's
            // `to_window` turns it back into an ordinary window for good, and
            // then nothing here finds it to hide or close it.
            if let Some(window) = app.get_webview_window(LABEL) {
                let _ = AsRef::<Webview>::as_ref(&window).set_focus();
            }
        }
    }

    pub fn hide(app: &AppHandle) {
        if let Ok(panel) = app.get_webview_panel(LABEL) {
            panel.hide();
        }
    }
}

/// An ordinary window without a frame that closes when it loses the focus.
#[cfg(not(target_os = "macos"))]
mod platform {
    use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

    use super::{FIRST_HEIGHT, LABEL, WIDTH};

    pub fn create(app: &AppHandle) -> tauri::Result<()> {
        let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
            .inner_size(WIDTH, FIRST_HEIGHT)
            .decorations(false)
            .visible(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .build()?;
        let handle = app.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Focused(false)) {
                super::close(&handle);
            }
        });
        Ok(())
    }

    pub fn is_visible(app: &AppHandle) -> bool {
        app.get_webview_window(LABEL)
            .is_some_and(|window| window.is_visible().unwrap_or(false))
    }

    pub fn show(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(LABEL) {
            // A window that cannot be shown or focused leaves the panel closed;
            // there is nowhere to say so.
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    pub fn hide(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.hide();
        }
    }
}
