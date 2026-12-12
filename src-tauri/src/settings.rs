//! Settings as the interface is told of them and changes them, and this
//! operating system's side of launch at login.
//!
//! What Settings hold and what follows from them is decided in
//! `sammy_deck_core::Settings`.

use std::sync::Arc;

use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode, WindowsEnableMode};
use sammy_deck_core::LaunchAtLogin;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;

/// What the operating system hands the app when it launches it at login, so
/// that the app knows to open no window.
pub const AT_LOGIN: &str = "--at-login";

/// The Settings, as a command is handed them.
type Settings<'a> = tauri::State<'a, Arc<sammy_deck_core::Settings>>;

/// The languages the interface is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "tr")]
    Turkish,
}

/// The icon's menu, the one piece of text the interface does not draw.
impl Language {
    pub fn open_deck(self) -> &'static str {
        match self {
            Self::English => "Open Deck",
            Self::Turkish => "Deck'i Aç",
        }
    }

    pub fn quit(self) -> &'static str {
        match self {
            Self::English => "Quit SammyDeck",
            Self::Turkish => "SammyDeck'ten Çık",
        }
    }
}

impl From<sammy_deck_core::Language> for Language {
    fn from(language: sammy_deck_core::Language) -> Self {
        match language {
            sammy_deck_core::Language::English => Self::English,
            sammy_deck_core::Language::Turkish => Self::Turkish,
        }
    }
}

/// What Settings says of the language: the operating system's, or one of the two.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Type)]
pub enum LanguageChoice {
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "tr")]
    Turkish,
}

impl From<sammy_deck_core::LanguageChoice> for LanguageChoice {
    fn from(choice: sammy_deck_core::LanguageChoice) -> Self {
        match choice {
            sammy_deck_core::LanguageChoice::System => Self::System,
            sammy_deck_core::LanguageChoice::English => Self::English,
            sammy_deck_core::LanguageChoice::Turkish => Self::Turkish,
        }
    }
}

impl From<LanguageChoice> for sammy_deck_core::LanguageChoice {
    fn from(choice: LanguageChoice) -> Self {
        match choice {
            LanguageChoice::System => Self::System,
            LanguageChoice::English => Self::English,
            LanguageChoice::Turkish => Self::Turkish,
        }
    }
}

/// Sent to both windows when the language the interface is in has changed.
#[derive(Clone, Debug, Serialize, Type, Event)]
pub struct LanguageChanged {
    language: Language,
}

/// The language the interface is in on this computer.
pub fn interface_language(settings: &sammy_deck_core::Settings) -> Language {
    settings
        .language(sys_locale::get_locale().as_deref())
        .into()
}

/// This operating system's side of launch at login.
struct LoginItem(AutoLaunch);

impl LaunchAtLogin for LoginItem {
    fn is_on(&self) -> sammy_deck_core::Result<bool> {
        self.0.is_enabled().map_err(login_error)
    }

    fn turn(&self, on: bool) -> sammy_deck_core::Result<()> {
        let turned = if on {
            self.0.enable()
        } else {
            self.0.disable()
        };
        match turned {
            // Windows says so when there is nothing to take away, which is
            // what was asked for.
            Err(auto_launch::Error::Io(problem))
                if !on && problem.kind() == std::io::ErrorKind::NotFound =>
            {
                Ok(())
            }
            turned => turned.map_err(login_error),
        }
    }
}

/// Stands in where the operating system's side could not be set up: launch at
/// login can neither be read nor changed, and Settings says why.
struct NoLoginItem(String);

impl LaunchAtLogin for NoLoginItem {
    fn is_on(&self) -> sammy_deck_core::Result<bool> {
        Err(login_error(&self.0))
    }

    fn turn(&self, _on: bool) -> sammy_deck_core::Result<()> {
        Err(login_error(&self.0))
    }
}

fn login_error(problem: impl std::fmt::Display) -> sammy_deck_core::Error {
    sammy_deck_core::Error::LaunchAtLogin(problem.to_string())
}

/// The operating system's side of launch at login for the program that is
/// running, wherever it is: a Launch Agent of the current user on macOS, the
/// current user's `Run` key on Windows.
///
/// A Launch Agent because it asks nothing of how the app is signed, and is
/// the only way on macOS that hands the app [`AT_LOGIN`]. Naming the app's
/// identifier in it has macOS list it under the app's name.
///
/// A development build has an entry of its own, so that trying the switch in
/// one neither shows nor replaces what an installed SammyDeck has set.
pub fn login_item(app: &AppHandle) -> Box<dyn LaunchAtLogin> {
    let identifier = app.config().identifier.as_str();
    // What the entry goes by: a file name among the Launch Agents on macOS,
    // where the custom is the identifier, and a name somebody reads elsewhere.
    let name = match (cfg!(target_os = "macos"), cfg!(debug_assertions)) {
        (true, false) => identifier.to_owned(),
        (true, true) => format!("{identifier}.dev"),
        (false, false) => "SammyDeck".to_owned(),
        (false, true) => "SammyDeck (dev)".to_owned(),
    };
    // The path as the operating system gives it. Made canonical, Windows
    // would be handed a form of it that its `Run` key is not known to take.
    let entry = std::env::current_exe()
        .map_err(login_error)
        .and_then(|program| {
            AutoLaunchBuilder::new()
                .set_app_name(&name)
                .set_app_path(&program.to_string_lossy())
                .set_args(&[AT_LOGIN])
                .set_bundle_identifiers(&[identifier])
                .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
                .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
                .build()
                .map_err(login_error)
        });
    match entry {
        Ok(entry) => Box::new(LoginItem(entry)),
        // Not worth refusing to start over: Settings says what is wrong.
        Err(problem) => Box::new(NoLoginItem(problem.to_string())),
    }
}

/// The language the interface is in.
#[tauri::command]
pub fn language(settings: Settings<'_>) -> Language {
    interface_language(&settings)
}

/// What Settings says of the language.
#[tauri::command]
pub fn language_choice(settings: Settings<'_>) -> LanguageChoice {
    settings.language_choice().into()
}

/// Puts the interface in a language, or has it follow the operating system:
/// both windows and the icon's menu, at once.
#[tauri::command]
pub fn choose_language(
    app: AppHandle,
    settings: Settings<'_>,
    choice: LanguageChoice,
) -> Result<(), String> {
    settings
        .choose_language(choice.into())
        .map_err(|problem| problem.to_string())?;
    let language = interface_language(&settings);
    crate::translate_menu(&app, language);
    // A window that is not told keeps its language until the next launch.
    let _ = LanguageChanged { language }.emit(&app);
    Ok(())
}

/// Whether SammyDeck launches at login.
#[tauri::command]
pub fn launches_at_login(settings: Settings<'_>) -> Result<bool, String> {
    settings
        .launches_at_login()
        .map_err(|problem| problem.to_string())
}

/// Has SammyDeck launch at login, or no longer. Answers with what the
/// operating system says of it then.
#[tauri::command]
pub fn launch_at_login(settings: Settings<'_>, on: bool) -> Result<bool, String> {
    settings
        .launch_at_login(on)
        .and_then(|()| settings.launches_at_login())
        .map_err(|problem| problem.to_string())
}
