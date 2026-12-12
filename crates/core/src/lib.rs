//! Application logic for Sammy Deck.
//!
//! This crate must not depend on Tauri: `src-tauri` is a thin bridge that
//! exposes these functions as commands, so everything here stays testable
//! with a plain `cargo test`.
//!
//! Monitors are controlled over the local network only (see
//! `docs/adr/0001-local-network-only.md`). [`PairingStore`] is the way in: it
//! finds the Monitors on the network, pairs with one, remembers the Pairing, and
//! hands out a [`PairedClient`] to control it. [`QuickPanel`] and [`Deck`] are
//! what the app's two windows show and do, and [`Settings`] is what the Deck's
//! Settings page holds.

#![deny(missing_docs)]

mod brightness;
mod capability;
mod client;
mod deck;
mod device_info;
mod discovery;
mod error;
mod quick_panel;
mod report;
mod rpc;
mod settings;
mod store;
mod tls;

pub use brightness::Brightness;
pub use capability::{Capability, Change, Kind, Reading, Value};
pub use client::{AccessToken, Address, GrantedPairing, MonitorClient};
pub use deck::{Deck, Found, PairingAttempt};
pub use device_info::MonitorInfo;
pub use discovery::{DiscoveredMonitor, Discovery, MDNS_PORT_VARIABLE};
pub use error::{Error, Result};
pub use quick_panel::{Card, Control, Controls, Inputs, Level, Opening, QuickPanel, Slider, State};
pub use report::{Answer, Explored, MethodReport, ProbeReport, Shape};
pub use settings::{Language, LanguageChoice, LaunchAtLogin, Settings};
pub use store::{
    CONFIG_DIR_VARIABLE, OsCredentialStore, PairedClient, PairedMonitor, PairingStore,
    SECRETS_VARIABLE, SecretStore, SecretsFile,
};
pub use tls::Fingerprint;
