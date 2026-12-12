//! Application logic for Sammy Deck.
//!
//! This crate must not depend on Tauri: `src-tauri` is a thin bridge that
//! exposes these functions as commands, so everything here stays testable
//! with a plain `cargo test`.
//!
//! Monitors are controlled over the local network only (see
//! `docs/adr/0001-local-network-only.md`). [`PairingStore`] is the way in: it
//! finds the Monitors on the network, pairs with one, remembers the Pairing, and
//! hands out a [`PairedClient`] to control it.

#![deny(missing_docs)]

mod brightness;
mod capability;
mod client;
mod device_info;
mod discovery;
mod error;
mod report;
mod rpc;
mod store;
mod tls;

pub use brightness::Brightness;
pub use capability::{Capability, Change, Kind, Reading, Value};
pub use client::{AccessToken, Address, GrantedPairing, MonitorClient};
pub use device_info::MonitorInfo;
pub use discovery::{DiscoveredMonitor, Discovery, MDNS_PORT_VARIABLE};
pub use error::{Error, Result};
pub use report::{Answer, Explored, MethodReport, ProbeReport, Shape};
pub use store::{
    CONFIG_DIR_VARIABLE, OsCredentialStore, PairedClient, PairedMonitor, PairingStore,
    SECRETS_VARIABLE, SecretStore, SecretsFile,
};
pub use tls::Fingerprint;

/// Builds the greeting shown for `name`.
pub fn greet(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        "Hello from Rust!".to_string()
    } else {
        format!("Hello, {name}! You've been greeted from Rust!")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets_by_name() {
        assert_eq!(
            greet("Sammy"),
            "Hello, Sammy! You've been greeted from Rust!"
        );
    }

    #[test]
    fn falls_back_when_name_is_blank() {
        assert_eq!(greet("   "), "Hello from Rust!");
    }
}
