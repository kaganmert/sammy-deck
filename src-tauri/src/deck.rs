//! The Deck's window, and what its interface asks for: the paired Monitors, the
//! Monitors on the network, pairing and forgetting.
//!
//! What the Deck shows and does is decided in `sammy_deck_core::Deck`. This
//! passes it on, in the shape the interface takes it.

use std::time::Duration;

use sammy_deck_core::{Address, PairedMonitor};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_specta::Event;

const LABEL: &str = "deck";
/// How long somebody has to approve the prompt on the Monitor.
pub const PAIRING_WAIT: Duration = Duration::from_secs(90);

/// The Deck, as a command is handed it.
type Deck<'a> = tauri::State<'a, sammy_deck_core::Deck>;

/// A page of the Deck that can be asked for by name.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    /// The Monitors, at whichever one the Deck was last on.
    Monitors,
    AddMonitor,
}

/// Sent to the Deck each time it is opened, with the page it is opened at.
#[derive(Clone, Debug, Serialize, Type, Event)]
pub struct DeckOpened {
    page: Page,
}

/// A Monitor this computer is paired with.
#[derive(Clone, Debug, Serialize, Type)]
pub struct Monitor {
    id: String,
    name: String,
    model: String,
    /// The address it was last reached at.
    host: String,
}

impl From<PairedMonitor> for Monitor {
    fn from(monitor: PairedMonitor) -> Self {
        Self {
            id: monitor.id,
            name: monitor.name,
            model: monitor.model,
            host: monitor.address.host,
        }
    }
}

/// Where a Monitor was found. The interface hands it back to pair with it.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    id: String,
    name: String,
    model: String,
    host: String,
    ip_control_port: u16,
    device_info_port: u16,
    /// Whether this computer is paired with it already.
    paired: bool,
    /// Whether it is something SammyDeck has not been tried with: a TV.
    untested: bool,
}

impl From<sammy_deck_core::Found> for Found {
    fn from(found: sammy_deck_core::Found) -> Self {
        Self {
            id: found.id,
            name: found.name,
            model: found.model,
            host: found.address.host,
            ip_control_port: found.address.ip_control_port,
            device_info_port: found.address.device_info_port,
            paired: found.paired,
            untested: found.untested,
        }
    }
}

/// How an attempt at Pairing ended.
#[derive(Clone, Debug, Serialize, Type)]
#[serde(tag = "is", rename_all = "camelCase")]
pub enum Pairing {
    Paired {
        monitor: Monitor,
    },
    /// Nobody approved the prompt on the Monitor, or somebody declined it.
    NotApproved,
    IpRemoteOff,
    /// Nothing answered at the address.
    NoAnswer,
    NotAMonitor,
    /// What was typed is not an address.
    NotAnAddress,
    Problem {
        reason: String,
    },
}

impl From<sammy_deck_core::Pairing> for Pairing {
    fn from(pairing: sammy_deck_core::Pairing) -> Self {
        use sammy_deck_core::Pairing as Ended;
        match pairing {
            Ended::Paired(monitor) => Self::Paired {
                monitor: monitor.into(),
            },
            Ended::NotApproved => Self::NotApproved,
            Ended::IpRemoteOff => Self::IpRemoteOff,
            Ended::NoAnswer => Self::NoAnswer,
            Ended::NotAMonitor => Self::NotAMonitor,
            Ended::NotAnAddress => Self::NotAnAddress,
            Ended::Problem(reason) => Self::Problem { reason },
        }
    }
}

/// Creates the Deck's window, hidden. Closing it hides it again.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("SammyDeck")
        .inner_size(720.0, 480.0)
        .min_inner_size(560.0, 360.0)
        .visible(false)
        .build()?;
    let hidden = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            // A window that cannot be hidden stays open, which loses nothing.
            let _ = hidden.hide();
        }
    });
    Ok(())
}

/// Opens the Deck at `page`, in front of the other windows.
pub fn open(app: &AppHandle, page: Page) {
    crate::panel::close(app);
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    // Shown first: a window that is not visible is not brought to the front.
    // If either fails there is no Deck to tell anything.
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = DeckOpened { page }.emit(app);
}

/// Opens the Deck at `page`.
#[tauri::command]
pub fn open_deck(app: AppHandle, page: Page) {
    open(&app, page);
}

/// The Monitors this computer is paired with, by name.
#[tauri::command]
pub fn paired_monitors(deck: Deck<'_>) -> Result<Vec<Monitor>, String> {
    deck.monitors()
        .map(|monitors| monitors.into_iter().map(Monitor::from).collect())
        .map_err(|problem| problem.to_string())
}

/// The Monitors that answer on the local network, by name.
#[tauri::command]
pub async fn find_monitors(deck: Deck<'_>) -> Result<Vec<Found>, String> {
    deck.find()
        .await
        .map(|found| found.into_iter().map(Found::from).collect())
        .map_err(|problem| problem.to_string())
}

/// Pairs with a Monitor that was found, and waits for the prompt on it to be
/// approved. Pairing again with a paired Monitor replaces the Pairing.
#[tauri::command]
pub async fn pair_with(deck: Deck<'_>, found: Found) -> Result<Pairing, ()> {
    let address = Address {
        host: found.host,
        ip_control_port: found.ip_control_port,
        device_info_port: found.device_info_port,
    };
    Ok(deck.pair_with(address).await.into())
}

/// Pairs with the Monitor at an address that was typed in.
#[tauri::command]
pub async fn pair_at(deck: Deck<'_>, typed: String) -> Result<Pairing, ()> {
    Ok(deck.pair_at(&typed).await.into())
}

/// Forgets the Pairing with a Monitor.
#[tauri::command]
pub fn forget(deck: Deck<'_>, monitor_id: String) -> Result<(), String> {
    deck.forget(&monitor_id)
        .map_err(|problem| problem.to_string())
}
