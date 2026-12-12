# SYK-05: Change Brightness from the Quick Panel

Status: ready-for-agent

## What to build

The first piece of the app that does something. SammyDeck sits in the macOS menu bar with no Dock icon. A click on its icon opens the Quick Panel: one card per paired Monitor, with the Monitor's name and a Brightness slider.

This issue is also where the look of the Quick Panel is settled. It is built to be looked at and used, on the fake Monitor and on a real one, and the user says what to change before the rest of the card is built in SYK-06.

It uses the Pairings `sammy pair` made. Pairing from the app comes in SYK-07.

## Acceptance criteria

- [ ] SammyDeck shows an icon in the menu bar and none in the Dock. The icon is a simple mark drawn for this issue, not the Tauri default.
- [ ] A click on the icon opens the Quick Panel under it. A click outside it or Esc closes it. It opens over a full-screen app and does not take the front app's place.
- [ ] The panel shows one card per paired Monitor, one under the other, with the Monitor's own name and its Brightness on the Monitor's own scale.
- [x] Dragging the slider changes the Monitor's Brightness while it is dragged. One request is on its way at a time; when it is answered only the latest position is sent. The slider shows the value the Monitor answered.
- [ ] A Brightness changed elsewhere (the remote, `sammy`) shows in the open panel within a few seconds. While the panel is closed nothing is asked of any Monitor.
- [ ] With no paired Monitor the panel says so and says how to pair (`sammy pair`, until SYK-07).
- [ ] The panel is in English or Turkish, following the operating system's language, and follows its light or dark appearance. "Brightness" is not translated.
- [ ] The look is close to the operating system's own: the system font and accent colour, no palette of its own.
- [x] What the panel shows and does is covered by automated tests against the fake Monitor.
- [ ] Verified by hand against a real Monitor.
- [x] The user has seen it and what they asked to change is recorded under Comments.

## Notes

Where tests go, as agreed in the spec: what the panel shows and does lives in Rust that does not depend on Tauri and is tested there against the fake Monitor (the cards, the one-request-at-a-time slider, reading only while open). The Tauri commands are thin wrappers. The interface is checked by hand; this issue adds no browser test harness.

Found while designing, to be checked against current documentation before use:

- `tauri-nspanel` gives a macOS panel that does not activate the app and joins full-screen Spaces; `tauri-plugin-positioner` places a window under the tray icon and needs the tray events forwarded to it.
- Hiding the Dock icon is the activation policy `Accessory`.

Developing against a real Monitor from an unsigned build asks for Keychain access again after every rebuild. Develop against the fake Monitor with `SAMMY_DECK_CONFIG_DIR` and `SAMMY_DECK_SECRETS=file`, as the README describes, and try the real one at the end.

## Comments

**Implemented on `feature/SYK-05`. Tried by the user, against the fake Monitor only.** The session that wrote it could not click a menu bar icon or take a picture of the screen, so every criterion that needs eyes on the running app stays open until the user has said it holds. The one ticked is the one the tests prove.

What the user saw and asked for (2026-12-12, development build, fake Monitor):

- The panel opened and the slider changed the Brightness, but after letting go the number went back to the old value and then, a moment later, to the new one. Cause: letting go of the slider made the interface show the last reading again, which was from before the drag. Fixed in the interface, and in `QuickPanel`, where a reading that was asked for before a change made from the panel no longer replaces what the Monitor answered to that change. The user tried it again and found the slider right.
- Nothing else was asked to be changed. The user did not say whether Esc, a click outside, or opening over a full-screen app work, so those boxes stay open and go with SYK-06, which works on the same window.

What stands behind each criterion as of now:

- The one-change-at-a-time slider, showing a Brightness that was changed elsewhere, and asking nothing while closed are `QuickPanel` in `crates/core`, tested against the fake Monitor (`crates/core/tests/quick_panel.rs`, 12 tests).
- Where the panel goes next to its icon is a function of its own with tests (`src-tauri/src/placement.rs`, 6 tests).
- The interface was looked at in headless Chrome through `/preview.html`, where a stand-in answers for the Rust side: two cards, a Monitor still being asked, a Monitor that does not answer, no paired Monitor, Pairings that cannot be read, in English and Turkish. Chrome is not the browser engine the app uses on macOS, and nothing was dragged there.
- The follow-the-pointer part of the slider is in the interface (`src/quick-panel/MonitorCard.tsx`) and has no automated test. It is where the bug above was.

Decisions worth knowing about:

- `QuickPanel` remembers what each Monitor last said. An opened panel shows that at once and then each Monitor's card as it answers, so a Monitor that is slow or does not answer holds back no card but its own. A Monitor that has never answered yet shows "Asking…".
- `QuickPanel::show_while_open` is the only thing that asks a Monitor anything without the user doing something. The window opens the panel when it shows and closes it when it hides; closing drops whatever was being asked.
- A position the slider passed through is never sent once a later one exists; its call answers with nothing. The knob follows the pointer while it is held, and the number is what the Monitor last answered.
- A Monitor that does not answer keeps its card and says "No answer". So does one whose Pairing it turns down, or that has no Brightness to tell. Telling Off from Unreachable is SYK-06.
- The right-click menu has Quit already. Without a Dock icon there would be no other way to quit. Open Deck joins it in SYK-07.
- The menu bar icon is a template image on macOS. On Windows the app's own icon stands in, since a black mark would vanish on a dark taskbar. The Windows side exists so that the app builds there; nobody has run it.
- The panel is centred on its icon, a gap below it, and then kept inside the part of the Display that windows may use. That one rule also puts it above a taskbar at the bottom. `tauri-plugin-positioner` was not used: it does not handle a taskbar at the side.
- The Rust side decides the language (`sys-locale`) and the interface asks it, so the menu and the panel cannot disagree. Why the Pairings could not be read is shown in English either way: it is the error's own text.
- `/preview.html` was added so that the look can be worked on, and looked at, without the app. It is not in the built app and is not a test.
- The scaffold's `opener` plugin is gone; nothing used it and the panel's window had its permissions.

Found in review and fixed: a Monitor that did not answer held back every card for seconds; a panel closed before it had begun to show went on asking; a close that found the window already hidden left the asking running; the keys may not have reached the interface, so Esc may not have worked (the interface is now given them on every opening; not seen to work yet); the window was placed with its old height after being resized; two placement tests passed whichever way the panel was put.

Not verified: that the panel opens under the icon and over a full-screen app without taking the front app's place; that a click outside and Esc close it; that it is see-through the way a system panel is; that the accent colour is the user's; Turkish in the app itself; a real Monitor; Windows beyond what CI builds.

Left as is: each request opens a new connection to the Monitor, so a drag pays for a TLS handshake per position sent. Whether that can be felt on a real Monitor is for the hand test to say.
