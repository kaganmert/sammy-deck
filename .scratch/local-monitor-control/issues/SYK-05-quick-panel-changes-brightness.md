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
- [ ] Dragging the slider changes the Monitor's Brightness while it is dragged. One request is on its way at a time; when it is answered only the latest position is sent. The slider shows the value the Monitor answered.
- [ ] A Brightness changed elsewhere (the remote, `sammy`) shows in the open panel within a few seconds. While the panel is closed nothing is asked of any Monitor.
- [ ] With no paired Monitor the panel says so and says how to pair (`sammy pair`, until SYK-07).
- [ ] The panel is in English or Turkish, following the operating system's language, and follows its light or dark appearance. "Brightness" is not translated.
- [ ] The look is close to the operating system's own: the system font and accent colour, no palette of its own.
- [x] What the panel shows and does is covered by automated tests against the fake Monitor.
- [ ] Verified by hand against a real Monitor.
- [ ] The user has seen it and what they asked to change is recorded under Comments.

## Notes

Where tests go, as agreed in the spec: what the panel shows and does lives in Rust that does not depend on Tauri and is tested there against the fake Monitor (the cards, the one-request-at-a-time slider, reading only while open). The Tauri commands are thin wrappers. The interface is checked by hand; this issue adds no browser test harness.

Found while designing, to be checked against current documentation before use:

- `tauri-nspanel` gives a macOS panel that does not activate the app and joins full-screen Spaces; `tauri-plugin-positioner` places a window under the tray icon and needs the tray events forwarded to it.
- Hiding the Dock icon is the activation policy `Accessory`.

Developing against a real Monitor from an unsigned build asks for Keychain access again after every rebuild. Develop against the fake Monitor with `SAMMY_DECK_CONFIG_DIR` and `SAMMY_DECK_SECRETS=file`, as the README describes, and try the real one at the end.

## Comments

**Implemented on `feature/SYK-05`. Nobody has seen the real panel yet.** The session that wrote it could not click a menu bar icon or take a picture of the screen. Every criterion that needs eyes on the running app is open until the user has tried it; the one ticked is the one the tests prove.

What stands behind each criterion as of now:

- The one-request-at-a-time slider, showing a Brightness that was changed elsewhere, and asking nothing while closed are `QuickPanel` in `crates/core`, tested against the fake Monitor (`crates/core/tests/quick_panel.rs`, 9 tests).
- Where the panel goes next to its icon is a function of its own with tests (`src-tauri/src/placement.rs`, 5 tests). It hangs below an icon in the upper half of the screen and stands above one in the lower half, so a Windows taskbar is covered without having been tried.
- The interface was looked at in headless Chrome through `/preview.html`, where a stand-in answers for the Rust side: two cards, a Monitor that does not answer, no paired Monitor, Pairings that cannot be read. Chrome is not the browser engine the app uses on macOS, and nothing was dragged.
- The app builds and starts, and stays up with the fake Monitor paired. That is all that is known about the window itself.

Decisions worth knowing about:

- `QuickPanel::show_while_open` is the only thing that asks a Monitor anything without the user doing something. The window starts it when it shows and ends it when it hides, so "closed asks nothing" is one place.
- A position the slider passed through is never sent once a later one exists; its call answers with nothing. The knob follows the pointer while it is held, and the number is always what the Monitor last answered.
- A reading that arrives while a change made in the panel is still on its way is not shown, since it may be older than the change.
- A Monitor that does not answer keeps its card and says "No answer". Telling Off from Unreachable is SYK-06.
- The right-click menu has Quit already. Without a Dock icon there would be no other way to quit. Open Deck joins it in SYK-07.
- The menu bar icon is a template image on macOS. On Windows the app's own icon stands in, since a black mark would vanish on a dark taskbar.
- The panel's position is worked out here instead of with `tauri-plugin-positioner`, which does not handle a taskbar on the left or right.
- "Quit" is the one piece of text the interface does not draw, so the Rust side asks the operating system for its language on its own (`sys-locale`).
- `/preview.html` was added so that the look can be worked on, and looked at, without the app. It is not in the built app.

Not verified: everything about the real window (that it opens under the icon, over a full-screen app, without taking the front app's place; that a click outside and Esc close it; that it is see-through the way a system panel is; that the accent colour is the user's), Turkish, a real Monitor, Windows beyond what CI builds.

Left as is: each request opens a new connection to the Monitor, so a drag pays for a TLS handshake per position sent. Whether that can be felt is for the hand test to say.
