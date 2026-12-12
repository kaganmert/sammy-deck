# SYK-08: Settings and the first run

Status: ready-for-agent
Blocked by: SYK-07

## What to build

The Settings page of the Deck, with the two things milestone 2 has to set: the language and launch at login. And the first run: someone who opens SammyDeck for the first time is taken to their Monitors instead of an empty panel.

The update check, keyboard access and installing the `sammy` command join Settings in later milestones.

## Acceptance criteria

- [ ] The sidebar of the Deck ends with Settings.
- [ ] Settings has a language choice: follow the operating system (the default), English, Turkish. Changing it changes the Quick Panel and the Deck at once.
- [ ] Settings has a launch at login switch, off by default. Switched on, SammyDeck starts in the menu bar at login without opening a window.
- [ ] On a launch with no paired Monitor, the Deck opens at Add Monitor.
- [ ] After the first Pairing made in the app, SammyDeck offers launch at login once, and does not ask again whatever the answer.
- [ ] Settings are kept between launches, next to the Pairings, and `sammy` is not affected by them.
- [ ] Covered by automated tests where it is logic; launch at login is verified by hand.

## Notes

Found while designing, to be checked against current documentation before use: `tauri-plugin-autostart` registers a LaunchAgent on macOS and does not offer the newer `SMAppService`; whether that matters for an unsigned build is not known.

## Comments
