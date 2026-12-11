# Tauri with a Rust core, not Electron

SammyDeck runs on macOS and Windows and stays resident in the menu bar or system tray all day, so its footprint matters more than it would for an app that is opened and closed. We chose Tauri 2 with a Rust core and a React/TypeScript interface over Electron with TypeScript throughout.

Electron would have kept the whole codebase in one language and lowered the bar for contributors, but it ships its own browser engine with every copy. The cost of Tauri is that the networking cannot live in the web layer (pinning a self-signed certificate, UDP, mDNS), so everything that talks to a Monitor is written in Rust.
