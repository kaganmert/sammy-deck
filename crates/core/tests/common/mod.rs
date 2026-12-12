//! What more than one of these test files stands in for.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use sammy_deck_core::{LaunchAtLogin, Result};

/// The operating system's side of launch at login, stood in for, so that no
/// test changes what this computer does at login. Clones share it, as two
/// launches of the app share the one operating system.
#[derive(Clone, Default)]
pub struct AtLogin {
    on: Arc<AtomicBool>,
    turned_on: Arc<AtomicUsize>,
}

impl AtLogin {
    /// How many times it was told to launch SammyDeck at login. Each time
    /// names the program that is running then.
    // Not every test file that shares this asks.
    #[allow(dead_code)]
    pub fn times_turned_on(&self) -> usize {
        self.turned_on.load(Ordering::SeqCst)
    }
}

impl LaunchAtLogin for AtLogin {
    fn is_on(&self) -> Result<bool> {
        Ok(self.on.load(Ordering::SeqCst))
    }

    fn turn(&self, on: bool) -> Result<()> {
        self.on.store(on, Ordering::SeqCst);
        if on {
            self.turned_on.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }
}
