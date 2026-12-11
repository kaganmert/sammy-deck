//! Runs a fake Monitor until interrupted, for trying SammyDeck without the hardware.
//!
//! It listens on the ports a real Monitor uses and announces itself the way one
//! does, so `sammy discover` finds it and `sammy pair` pairs with it.

use sammy_deck_fake_monitor::{FakeMonitor, Options};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let monitor = FakeMonitor::start(Options {
        ip_control_port: 1516,
        device_info_port: 8001,
        mdns_port: Some(5353),
        ..Options::default()
    })
    .await?;

    println!(
        "Fake Monitor listening on {} (IP Control on port {}, device info on port {}).",
        monitor.host(),
        monitor.ip_control_port(),
        monitor.device_info_port()
    );
    println!("It approves every Pairing request. Find it and pair with it:");
    println!("  sammy discover");
    println!("  sammy pair {}", monitor.host());
    println!("Press Ctrl-C to stop.");

    tokio::signal::ctrl_c().await
}
