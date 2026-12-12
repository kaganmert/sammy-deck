//! What the Settings page of the Deck holds: the language the interface is in,
//! and launch at login.
//!
//! The language is kept in a file next to the Pairings. Whether SammyDeck
//! launches at login is kept by the operating system, which is asked each time:
//! somebody can take SammyDeck off the login items there. The `sammy` command
//! reads none of this.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::store::{config_dir, read_json, write_json};

const SETTINGS_FILE: &str = "settings.json";

/// A language the interface is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// English, which is also what a system in any other language gets.
    English,
    /// Turkish.
    Turkish,
}

/// What Settings says of the language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LanguageChoice {
    /// The operating system's language.
    #[default]
    System,
    /// English, whatever the operating system speaks.
    English,
    /// Turkish, whatever the operating system speaks.
    Turkish,
}

impl LanguageChoice {
    /// The language this comes to on a system whose locale is `system`, such
    /// as `tr-TR`.
    fn spoken(self, system: Option<&str>) -> Language {
        match self {
            Self::English => Language::English,
            Self::Turkish => Language::Turkish,
            Self::System => {
                // The language is what a locale starts with, up to the first
                // thing that is not a letter: `tr`, `tr-TR`, `tr_TR.UTF-8`.
                let language = system
                    .unwrap_or_default()
                    .split(|letter: char| !letter.is_ascii_alphabetic())
                    .next()
                    .unwrap_or_default();
                if language.eq_ignore_ascii_case("tr") {
                    Language::Turkish
                } else {
                    Language::English
                }
            }
        }
    }
}

/// The operating system's side of launch at login.
pub trait LaunchAtLogin: Send + Sync {
    /// Whether the operating system launches SammyDeck at login.
    fn is_on(&self) -> Result<bool>;
    /// Has the operating system launch SammyDeck at login, or no longer.
    fn turn(&self, on: bool) -> Result<()>;
}

/// What the file holds. Anything it does not say is as it is before anybody
/// set it.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Kept {
    language: LanguageChoice,
    /// Whether launch at login has been offered after a Pairing. It is offered once.
    launch_at_login_offered: bool,
}

/// The Settings of the app.
pub struct Settings {
    path: PathBuf,
    at_login: Box<dyn LaunchAtLogin>,
    /// Held while the file is read, changed and written back.
    changing: Mutex<()>,
}

impl Settings {
    /// Opens the Settings of the current user, next to their Pairings,
    /// honouring [`CONFIG_DIR_VARIABLE`](crate::CONFIG_DIR_VARIABLE).
    pub fn open_default(at_login: Box<dyn LaunchAtLogin>) -> Result<Self> {
        Ok(Self::new(config_dir()?, at_login))
    }

    /// Settings kept in `dir`, on an operating system whose side of launch at
    /// login is `at_login`.
    pub fn new(dir: impl Into<PathBuf>, at_login: Box<dyn LaunchAtLogin>) -> Self {
        Self {
            path: dir.into().join(SETTINGS_FILE),
            at_login,
            changing: Mutex::new(()),
        }
    }

    /// What Settings says of the language.
    pub fn language_choice(&self) -> LanguageChoice {
        self.kept().language
    }

    /// The language the interface is in, on a system whose locale is `system`.
    pub fn language(&self, system: Option<&str>) -> Language {
        self.language_choice().spoken(system)
    }

    /// Puts the interface in a language, or has it follow the operating system.
    pub fn choose_language(&self, choice: LanguageChoice) -> Result<()> {
        self.keep(|kept| kept.language = choice)
    }

    /// Whether SammyDeck launches at login.
    pub fn launches_at_login(&self) -> Result<bool> {
        self.at_login.is_on()
    }

    /// Has SammyDeck launch at login, or no longer.
    pub fn launch_at_login(&self, on: bool) -> Result<()> {
        self.at_login.turn(on)
    }

    /// Whether launch at login is to be offered, now that a Pairing was made
    /// in the app. It is offered once: asking this is what uses the offer up,
    /// also when there is nothing to offer because it is on already.
    pub(crate) fn offers_launch_at_login(&self) -> bool {
        if self.kept().launch_at_login_offered {
            return false;
        }
        // An offer that cannot be remembered would be made after every
        // Pairing, so it is not made.
        let remembered = self.keep(|kept| kept.launch_at_login_offered = true);
        remembered.is_ok() && !self.launches_at_login().unwrap_or(false)
    }

    /// What the file holds. A file that is missing or cannot be read holds
    /// nothing: no Setting is worth refusing to start over, and the next
    /// change writes a file that can be read.
    fn kept(&self) -> Kept {
        read_json(&self.path).ok().flatten().unwrap_or_default()
    }

    fn keep(&self, change: impl FnOnce(&mut Kept)) -> Result<()> {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kept = self.kept();
        change(&mut kept);
        write_json(&self.path, &kept)
    }
}
