# Local monitor control (v0.1)

SammyDeck controls Samsung smart monitors from the desktop, over the local network only. This spec records what v0.1 is and how it behaves. Vocabulary is defined in `GLOSSARY.md`; the reasoning behind the larger decisions is in `docs/adr/`.

## Why

Samsung smart monitors (ViewFinity S9, the M series) run Tizen and do not implement DDC/CI, so the usual tools cannot change their Brightness from a computer. They do answer on the local network. SammyDeck uses that to give a computer the control the remote has, and more.

## Principles

- **Local network only.** No Samsung account, no cloud, no telemetry, no crash reporting. The only outbound connection is a check for new releases on GitHub, and it can be switched off. (ADR-0001)
- **Trusted local network.** The security model assumes the network the Monitor is on is trusted. The README says so plainly and promises nothing stronger than Samsung's own design gives.
- **Monitors are the target; TVs are not turned away.** A Samsung TV that speaks the same protocol works, labelled as untested.
- **Never write a trial value unasked.** Anything that changes what is on screen in order to find something out only happens when the user starts it. (ADR-0003)

## Product

- Lives in the macOS menu bar and the Windows system tray, with no Dock icon. A click on the icon opens the Quick Panel, which closes on a click outside it or on Esc. A right click opens a short menu: Open Deck, Check for Updates, Quit. Supports macOS 13+ and Windows 10/11.
- Values are shown on the Monitor's own scale, never converted to percentages. Capabilities are named as the Monitor's English on-screen menu names them.
- Interface in English and Turkish from the start; code and documentation in English. The interface follows the operating system's language, which Settings can override, and its light or dark appearance. Capability names are not translated.
- A `sammy` command line program ships alongside the app and shares its Pairings. It prints JSON with `--json`.

### Quick Panel

- One card per paired Monitor, one under the other: its name, Brightness, volume with mute, Input and power. Designed by hand, close to the operating system's own look: the system font, the system's appearance and accent colour, no palette of its own.
- A Monitor keeps its own name. SammyDeck does not rename Monitors.
- A slider writes while it is dragged. One request is on its way at a time; when it is answered, only the latest position is sent, and the ones in between are skipped. The slider shows the value the Monitor answered.
- A Capability the Monitor does not have has no control on its card. One that is Unavailable is shown greyed.
- Input is a label while only one Input is known for that Monitor, and a choice once more are known.
- The power button stands apart from the sliders. Turning a Monitor off asks for no confirmation.
- A Monitor that is Off shows only its name, that it is Off, and the button that turns it on.
- A Monitor that is Unreachable says so, with the likely reasons, and offers nothing to press.
- With no paired Monitor the panel says so and leads to Add Monitor in the Deck.

### Deck

- The full window. A sidebar lists each paired Monitor, then Add Monitor, then Settings. There is no separate settings window.
- A Monitor's page shows what it is (name, model, address), lets the user forget it, and holds every Capability it has, each drawn from its Kind (a range as a slider, a switch as a switch, a choice as a list), so a newly probed Capability appears without new interface code.
- Capabilities are in three groups: Picture, Sound and General (Input, power, Game Mode, Auto Power Off). An Unavailable one stays in its place, greyed.
- Add Monitor finds Monitors, pairs with the chosen one, takes an address by hand, and explains where IP Remote is when it is off.
- Settings holds language, launch at login, the update check, keyboard access and installing the `sammy` command.

## Behaviour

### Finding and pairing

- Monitors are discovered on the local network automatically; an address can also be entered by hand for networks that block discovery.
- Pairing shows a prompt on the Monitor that a person approves with its remote. If IP Remote is off on the Monitor, SammyDeck explains where to turn it on.
- Access tokens are kept in the operating system's credential store (Keychain, Credential Manager). The certificate the Monitor presented while pairing is pinned.
- First run: the Deck opens at Add Monitor with the list of found Monitors; then two optional steps that are both off by default: keyboard access (Accessibility permission on macOS) and launch at login.

### Capabilities

- On connecting, SammyDeck probes read-only which Capabilities the Monitor answers, and remembers the result. There are no per-model tables. (ADR-0003)
- The valid values of a choice (Inputs, picture modes) come from candidates shipped with the app, from values the Monitor reports on its own over time, and from a "Detect" run the user starts, which tries candidates and restores the starting value.
- Guessing does not find the names of Inputs: an S9 refused eleven likely names. **Learn Inputs** is how they are found: for a minute SammyDeck reads the Input once a second while the user steps through the Inputs with the remote, and every name seen is kept. Nothing is written.
- Capabilities with no direct method (colour temperature, gamma, HDR) are out of scope for v0.1: reaching them means replaying remote-control keys through the menu, which breaks when the menu changes.

### State

- Values can change behind SammyDeck's back (the remote, another computer). State is read when the Quick Panel or Deck opens and every few seconds while one is open. Nothing polls in the background while both are closed.
- A keyboard step reads the current value immediately before writing.

### Several Monitors and Displays

- A Monitor and a Display are different things and are matched by the user, on the Monitor's page in the Deck: a list of this computer's Displays, and "Not connected to this computer". Operating systems report both S9s under the same name, and the serial number the cable reports does not match the one the Monitor reports on the network, so this cannot be automatic.
- **Identify** changes one Monitor's Brightness for a second and a half (to 0, or to 50 when it is below 10) and puts it back, so the user can see which Display it is.
- Each Monitor has its own controls. A "set together" switch makes a change write the same absolute value to all of them. It applies in the Quick Panel and to shortcuts, and covers Brightness, volume, Input and power. The cards stay separate, since their values can differ. The Deck always writes to one Monitor.
- **Home Input**: the Input this computer appears on, per Monitor, learned once a Monitor is matched to a Display. Two shortcuts use it: bring this Monitor to this computer, and send it to the other Input. This serves the main two-computer setup: a Mac and a Windows PC on the same Monitors, each running SammyDeck. It is designed in detail when a second computer is connected to a Monitor; see Milestones and Open.

### Keyboard

- macOS: brightness keys adjust the Monitor under the pointer and are left to macOS when the pointer is on the built-in display. Volume keys adjust a Monitor when it is the audio output.
- Both platforms: every action can be given a global shortcut: Brightness up and down, volume up and down, mute, power, open the Quick Panel, and the two Home Input actions. None is assigned until the user assigns it. On Windows, which has no brightness keys on desktop keyboards, this is the main way.
- A key press changes Brightness by 3 and volume by 2.
- The Monitor shows its own indicator when its Brightness or volume is changed over the network, so SammyDeck draws none.
- Without a Monitor–Display match, brightness keys adjust all Monitors together.

### Power

- Turning a Monitor on uses IP Control. An S9 that is Off still answers IP Control: it reports its power as Off, its Brightness can be read, reading does not turn it on, and it turned on in under seven seconds.
- Wake-on-LAN is added only if a Monitor is found that stops answering while it is Off. It could not be tried on the S9, which never stopped answering. See Open.

## Distribution

- Installers on GitHub Releases, with one-click update from inside the app. The check for a new release runs at launch and once a day, and can be switched off. A new release shows as one line at the bottom of the Quick Panel and is installed only when the user clicks.
- An unsigned release marked as a pre-release is published at the end of milestones 2 and 3.
- On macOS the `sammy` command is put on the PATH by a button in Settings, which links it into `/usr/local/bin`. No Homebrew package in v0.1.
- macOS is signed and notarized for v0.1. An unsigned app loses its Accessibility permission and is asked for Keychain access again on every update, which makes the keyboard unusable for anyone but its developer. The paid Apple Developer membership is bought by the time the keyboard work of milestone 3 starts.
- Windows is unsigned at first (users see a SmartScreen warning). Windows 11 machines with Smart App Control block an unsigned installer outright; what to do about that is decided in milestone 4.

## How it is built

- Tauri 2: a Rust core and a React + TypeScript interface with Tailwind and shadcn/ui. (ADR-0002)
- `crates/core` holds everything that talks to a Monitor and must not depend on Tauri. `crates/cli` is the `sammy` command. `crates/fake-monitor` is a stand-in Monitor built from answers recorded on a real S9; automated tests run against it, and contributors without the hardware can develop against it. Tests against a real Monitor are done by hand.
- What the Quick Panel and the Deck show and do is decided in Rust that does not depend on Tauri, and is tested there against the fake Monitor. The Tauri commands are thin, and the interface itself is checked by hand.
- `sammy probe` can print a report with everything identifying removed, for users of other models to paste into a GitHub issue. SammyDeck sends nothing itself.

## Milestones

1. Core, `sammy`, and the fake Monitor, verified on a real S9. (SYK-01 to SYK-04, done)
2. Quick Panel on macOS: Brightness, volume, Input, power. The Deck window with Monitors (find, pair, forget) and Settings. (SYK-05 to SYK-09)
3. The Deck's Capabilities, shortcuts and keyboard, Monitor–Display matching, set together.
4. Windows pass, Home Input and Learn Inputs, packaging, updates. Then v0.1.

Windows builds run in CI from the first day; hands-on Windows testing happens in milestone 4. Home Input and Learn Inputs are in milestone 4 because a second computer on a Monitor is what makes them testable, and that is the Windows PC.

## Not in v0.1

Each of these gets its own design session when its turn comes: profiles and schedules, switching Monitors off and on with the computer's sleep, a virtual remote, launching apps on the Monitor, sending media to it.

## Open

- **Two computers, one Pairing?** Pairing a second time from the same computer made the first access token stop working. It is not known whether the Monitor keeps one token in all or one per computer. If it is one in all, a Mac and a PC cannot each pair on their own, and the design needs a way for both to use the same Pairing. To be settled by pairing from a second computer.
- **Does a Monitor report the Input it was switched to?** Assumed, not seen: the S9 at hand has nothing on its other Input. Home Input and Learn Inputs rest on it. What the S9's other Inputs are called is not known either.
- Whether a Monitor that has been Off for hours still answers IP Control. Minutes were tried; a night was not. This decides whether Wake-on-LAN is needed.
- Whether the Deck window reliably comes to the front in an app with no Dock icon. macOS does not promise it. To be tried in milestone 2; if it cannot be made reliable, showing a Dock icon while the Deck is open is the fallback, and that is the user's call.
- Whether every Monitor presents the same IP Control certificate. If so, pinning proves little about which Monitor is answering. To be settled by comparing two Monitors.
- What the protocol's `brightness` setting (not Brightness, which the protocol calls `backlight`) is called in the Monitor's menu.
- What a Monitor answers when a Pairing prompt is declined rather than approved.
