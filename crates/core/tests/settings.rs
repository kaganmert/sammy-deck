//! What Settings keeps: the language the interface is in, and launch at login.

mod common;

use std::fs;

use sammy_deck_core::{Language, LanguageChoice, LaunchAtLogin, Settings};
use tempfile::TempDir;

use crate::common::AtLogin;

fn settings_in(dir: &TempDir) -> Settings {
    Settings::new(dir.path(), Box::new(AtLogin::default()))
}

#[test]
fn the_language_follows_the_operating_system_until_one_is_chosen() {
    let dir = TempDir::new().unwrap();
    let settings = settings_in(&dir);

    assert_eq!(settings.language_choice(), LanguageChoice::System);
    assert_eq!(settings.language(Some("tr-TR")), Language::Turkish);
    assert_eq!(settings.language(Some("en-US")), Language::English);
}

#[test]
fn a_system_language_the_interface_is_not_in_gets_english() {
    let dir = TempDir::new().unwrap();
    let settings = settings_in(&dir);

    assert_eq!(settings.language(Some("de-DE")), Language::English);
    assert_eq!(settings.language(None), Language::English);
}

#[test]
fn only_turkish_itself_is_taken_for_turkish() {
    let dir = TempDir::new().unwrap();
    let settings = settings_in(&dir);

    assert_eq!(settings.language(Some("tr")), Language::Turkish);
    assert_eq!(settings.language(Some("tr_TR.UTF-8")), Language::Turkish);
    assert_eq!(settings.language(Some("TR-CY")), Language::Turkish);
    // Taroko, a language whose code only starts the same way.
    assert_eq!(settings.language(Some("trv-TW")), Language::English);
}

#[test]
fn a_chosen_language_is_spoken_whatever_the_operating_system_speaks() {
    let dir = TempDir::new().unwrap();
    let settings = settings_in(&dir);

    settings.choose_language(LanguageChoice::Turkish).unwrap();

    assert_eq!(settings.language_choice(), LanguageChoice::Turkish);
    assert_eq!(settings.language(Some("en-US")), Language::Turkish);
}

#[test]
fn the_chosen_language_is_kept_between_launches() {
    let dir = TempDir::new().unwrap();
    settings_in(&dir)
        .choose_language(LanguageChoice::English)
        .unwrap();

    let next_launch = settings_in(&dir);

    assert_eq!(next_launch.language_choice(), LanguageChoice::English);
    assert_eq!(next_launch.language(Some("tr-TR")), Language::English);
}

#[test]
fn following_the_operating_system_can_be_chosen_again() {
    let dir = TempDir::new().unwrap();
    let settings = settings_in(&dir);
    settings.choose_language(LanguageChoice::English).unwrap();

    settings.choose_language(LanguageChoice::System).unwrap();

    assert_eq!(settings.language(Some("tr-TR")), Language::Turkish);
}

#[test]
fn settings_that_cannot_be_read_count_as_never_set_and_can_be_set_again() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("settings.json"), "not settings").unwrap();
    let settings = settings_in(&dir);

    assert_eq!(settings.language_choice(), LanguageChoice::System);

    settings.choose_language(LanguageChoice::Turkish).unwrap();

    assert_eq!(settings.language_choice(), LanguageChoice::Turkish);
}

#[test]
fn launch_at_login_is_off_until_it_is_turned_on() {
    let dir = TempDir::new().unwrap();
    let settings = settings_in(&dir);

    assert!(!settings.launches_at_login().unwrap());

    settings.launch_at_login(true).unwrap();

    assert!(settings.launches_at_login().unwrap());
}

#[test]
fn launch_at_login_is_what_the_operating_system_says_it_is() {
    let dir = TempDir::new().unwrap();
    let at_login = AtLogin::default();
    let settings = Settings::new(dir.path(), Box::new(at_login.clone()));
    settings.launch_at_login(true).unwrap();

    // Somebody takes SammyDeck off the login items in the operating system's own settings.
    at_login.turn(false).unwrap();

    assert!(!settings.launches_at_login().unwrap());
}

#[test]
fn launch_at_login_that_is_on_is_made_to_name_the_running_program_at_launch() {
    let dir = TempDir::new().unwrap();
    let at_login = AtLogin::default();
    let settings = Settings::new(dir.path(), Box::new(at_login.clone()));
    settings.launch_at_login(true).unwrap();

    // The app is launched again, perhaps from where it was moved to since.
    settings.renew_launch_at_login();

    assert_eq!(at_login.times_turned_on(), 2);
    assert!(settings.launches_at_login().unwrap());
}

#[test]
fn launch_at_login_that_is_off_stays_off_at_launch() {
    let dir = TempDir::new().unwrap();
    let at_login = AtLogin::default();
    let settings = Settings::new(dir.path(), Box::new(at_login.clone()));

    settings.renew_launch_at_login();

    assert_eq!(at_login.times_turned_on(), 0);
    assert!(!settings.launches_at_login().unwrap());
}
