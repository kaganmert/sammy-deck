//! Application logic for Sammy Deck.
//!
//! This crate must not depend on Tauri: `src-tauri` is a thin bridge that
//! exposes these functions as commands, so everything here stays testable
//! with a plain `cargo test`.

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
