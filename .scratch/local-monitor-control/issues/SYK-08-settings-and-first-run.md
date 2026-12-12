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

**Implemented on `feature/SYK-08`. Nobody has pressed anything in the app yet, and nobody has logged in with launch at login switched on.** No criterion is ticked: each one ends at something on screen or at a login, and the session that wrote this can do neither. What stands behind each is below.

What the tests prove (`crates/core/tests/settings.rs`, 11 tests, and 7 more in `crates/core/tests/deck.rs`, against the fake Monitor and a stand-in for the operating system's side of launch at login):

- The language follows the operating system until one is chosen, a chosen one is spoken whatever the system speaks, following the system can be chosen again, and the choice is kept between launches. A system in neither language gets English. Only the language `tr` is taken for Turkish, not every locale that starts with those letters.
- Launch at login is off until it is turned on, and is whatever the operating system says it is. At launch, launch at login that is on is turned on anew, and one that is off is left alone.
- The first Pairing made in the Deck comes with the offer of launch at login and no later one does, at this launch or a later one. An attempt that made no Pairing leaves the offer for the one that does. With launch at login on already there is nothing to offer, then or later.
- At launch the Deck opens while no Monitor is paired, and not at a launch at login.
- Choosing a language leaves the Pairings as they were. `sammy` reads no Settings: they are in a file of their own, `settings.json`, next to `monitors.json`, that only the app opens.

What was measured in a build of the app, with a configuration directory and a home directory of its own so that nothing of the user's was touched:

- Launched with no paired Monitor: the Deck's window was on screen and SammyDeck was the front app. Launched the same way with `--at-login`: no window.
- Launch at login turned on and off through `Settings` (a hook that is not in the code any more stood in for the switch): on wrote `~/Library/LaunchAgents/com.kaganmert.sammydeck.plist`, which `plutil -lint` accepts, naming the running program with `--at-login`, `RunAtLoad`, and the app's identifier under `AssociatedBundleIdentifiers`; off removed it; asking in between answered on, then off.
- Launched with an entry in place that named a program somewhere else: afterwards the entry named the running program.
- The interface was looked at in headless Chrome through `/preview.html?window=deck`: Settings in English and Turkish, the offer after a Pairing in both, and the Deck after Turkish was chosen in the list, where the page stayed Settings and the sidebar and the page were in Turkish without anything being opened again.

Decisions worth knowing about:

- **`auto-launch` instead of `tauri-plugin-autostart`.** Checked against what is published now, as the note above asks: the plugin (2.7.0) still offers a Launch Agent or AppleScript on macOS and nothing else, and does not put the app's identifier in the Launch Agent. The library under it (`auto-launch` 0.6.1) does that, and has `SMAppService` as well. So the app uses the library itself, from Rust only: no plugin, no commands of somebody else's for the interface to call.
- **A Launch Agent on macOS, not `SMAppService`.** A Launch Agent is a file `launchd` reads, so how the app is signed does not come into it, and it is the one way on macOS that hands the app an argument. Whether `SMAppService` registers an unsigned build was not tried. Once builds are signed (milestone 3) this is worth looking at again: the change is one line, and the argument would have to go.
- **`--at-login`.** What launches SammyDeck at login hands it this, and with it the app opens no window. Without it, the two criteria "starts at login without opening a window" and "with no paired Monitor the Deck opens" would meet for somebody who switched launch at login on and has no Monitor paired.
- **The operating system keeps launch at login, not the Settings file.** The switch shows whether the entry is there, asked each time the page is opened or the window gets the focus. On Windows it is the current user's `Run` key.
- **At launch, an entry that is there is written anew**, so it names the program where it is now: an app that was moved is launched from its new place after it has been opened there once.
- **A development build has an entry of its own** (`com.kaganmert.sammydeck.dev` on macOS), so trying the switch from `pnpm tauri dev` neither shows nor replaces what an installed SammyDeck has set.
- **If the operating system's side cannot be set up, the app starts all the same**, and Settings says why the switch cannot be used.
- **The offer is used up when it is made**, not when it is answered: an offer that is left alone, or that goes away with a change of page, is not made again. Settings has the switch. A Pairing made with `sammy pair` does not count as the first one made in the app. With launch at login on already, the first Pairing uses the offer up without showing it.
- **The Deck opens at launch only when the Pairings were read and there are none.** Pairings that cannot be read open nothing; the Quick Panel says so when it is opened.
- **Settings that cannot be read count as never set**, and the next change writes a file that can be read. No Setting is worth refusing to start over.
- **Both windows are drawn again in the new language** when it changes, without being opened again, and the icon's menu is made anew. A system language that changes while the app runs is noticed at the next launch.
- The language list names English and Türkçe in their own words in both languages.
- The window that opens at launch is shown before its page has loaded, so the page asks whether its window is visible when it starts.

Found in review and fixed: the path handed to Windows was made canonical, a form its `Run` key is not known to take; a failure to set up the operating system's side kept the app from starting; a development build wrote the entry an installed SammyDeck reads; an app that was moved kept a switch that said on and was not launched; a second Pairing finishing took an offer that was still on screen away; two Pairings ending at once could both have come with the offer; `settings.json` spelled its keys another way than `monitors.json`; names that said less than they should (`first_run`, a query that used the offer up, three meanings of `at_login`); the stand-in for the operating system was written out in two test files. Settings and launch at login are in the glossary now.

Seen while this was being written, from the files of a development build the user was trying at the time: a Pairing was made in the app, and five seconds after it the Launch Agent was written. That is the offer being made and answered with yes, by somebody at the app. It was a build from before the development build had an entry of its own, so the entry it wrote has the installed app's name and names the development build; it is the user's to remove.

Known and left: the switch says whether the entry is there. On macOS 13 and later SammyDeck can also be switched off under Login Items in System Settings; whether that removes the entry was not tried, and if it does not, the switch would say on while nothing is launched. From `pnpm tauri dev` the entry names the development build, which shows nothing without its dev server (the README says so). An offer that is used up before it is drawn (the app is quit at that moment) is not made again. The page of the Deck that opens at launch was not seen, only its window. Nothing in the interface is tested: the repository has no harness for it. Update check, keyboard access and installing `sammy` join Settings later, as the issue says.

Not verified: everything in the app itself (the Settings page, the list, the switch, the offer and its two answers, the menu changing language, the Quick Panel changing language), a login with launch at login on, and Windows.
