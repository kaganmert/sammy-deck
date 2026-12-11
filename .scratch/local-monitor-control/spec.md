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

- Lives in the macOS menu bar and the Windows system tray. Supports macOS 13+ and Windows 10/11.
- **Quick Panel**: Brightness, volume, Input and power for each Monitor. Designed by hand.
- **Deck**: every Capability of every Monitor, each drawn from its kind (a range as a slider, an on/off as a switch, a choice as a list), so a newly probed Capability appears without new interface code.
- Values are shown on the Monitor's own scale, never converted to percentages. Capabilities are named as the Monitor's English on-screen menu names them.
- Interface in English and Turkish; code and documentation in English. Follows the operating system's light or dark appearance.
- A `sammy` command line program ships alongside the app and shares its Pairings and settings. It prints JSON with `--json`.

## Behaviour

### Finding and pairing

- Monitors are discovered on the local network automatically; an address can also be entered by hand for networks that block discovery.
- Pairing shows a prompt on the Monitor that a person approves with its remote. If IP Remote is off on the Monitor, SammyDeck explains where to turn it on.
- Access tokens are kept in the operating system's credential store (Keychain, Credential Manager). The certificate the Monitor presented while pairing is pinned.
- First run: list of found Monitors, pair the chosen ones, then two optional steps that are both off by default: keyboard access (Accessibility permission on macOS) and launch at login.

### Capabilities

- On connecting, SammyDeck probes read-only which Capabilities the Monitor answers, and remembers the result. There are no per-model tables. (ADR-0003)
- The valid values of a choice (Inputs, picture modes) come from candidates shipped with the app, from values the Monitor reports on its own over time, and from a "Detect" run the user starts, which tries candidates and restores the starting value.
- Settings with no direct method (colour temperature, gamma, HDR) are out of scope for v0.1: reaching them means replaying remote-control keys through the menu, which breaks when the menu changes.

### State

- Values can change behind SammyDeck's back (the remote, another computer). State is read when the Quick Panel or Deck opens and every few seconds while one is open. Nothing polls in the background while both are closed.
- A keyboard step reads the current value immediately before writing.

### Several Monitors and Displays

- A Monitor and a Display are different things and are matched by the user. An "Identify" button dips one Monitor's Brightness briefly so the user can see which Display it is. Operating systems report both S9s under the same name, and the serial number the cable reports does not match the one the Monitor reports on the network, so this cannot be automatic.
- Each Monitor has its own controls. A "set together" switch makes a change write the same absolute value to all of them.
- **Home Input**: the Input this computer appears on, per Monitor, learned once a Monitor is matched to a Display. Two shortcuts use it: bring this Monitor to this computer, and send it to the other Input. This serves the main two-computer setup: a Mac and a Windows PC on the same Monitors, each running SammyDeck. How the two computers hold a Pairing at the same time is open; see below.

### Keyboard

- macOS: brightness keys adjust the Monitor under the pointer and are left to macOS when the pointer is on the built-in display. Volume keys adjust a Monitor when it is the audio output.
- Both platforms: every action can be given a global shortcut. On Windows, which has no brightness keys on desktop keyboards, this is the main way.
- Without a Monitor–Display match, brightness keys adjust all Monitors together.

### Power

- Turning a Monitor on tries IP Control first and falls back to Wake-on-LAN.

## Distribution

- Installers on GitHub Releases, with one-click update from inside the app.
- Windows is unsigned at first (users see a SmartScreen warning). macOS is signed and notarized if a paid Apple Developer membership is available; otherwise unsigned, with the opening steps in the README.

## How it is built

- Tauri 2: a Rust core and a React + TypeScript interface with Tailwind and shadcn/ui. (ADR-0002)
- `crates/core` holds everything that talks to a Monitor and must not depend on Tauri. `crates/cli` is the `sammy` command. `crates/fake-monitor` is a stand-in Monitor built from answers recorded on a real S9; automated tests run against it, and contributors without the hardware can develop against it. Tests against a real Monitor are done by hand.
- `sammy probe` can print a report with everything identifying removed, for users of other models to paste into a GitHub issue. SammyDeck sends nothing itself.

## Milestones

1. Core, `sammy`, and the fake Monitor, verified on a real S9. (SYK-01 to SYK-04)
2. Quick Panel on macOS: Brightness, volume, Input, power.
3. Deck, shortcuts, Monitor–Display matching, set together, Home Input.
4. Windows pass, packaging, updates. Then v0.1.

Windows builds run in CI from the first day; hands-on Windows testing happens in milestone 4.

## Not in v0.1

Each of these gets its own design session when its turn comes: profiles and schedules, switching Monitors off and on with the computer's sleep, a virtual remote, launching apps on the Monitor, sending media to it.

## Open

- **Two computers, one Pairing?** Pairing a second time from the same computer made the first access token stop working. It is not known whether the Monitor keeps one token in all or one per computer. If it is one in all, a Mac and a PC cannot each pair on their own, and the design needs a way for both to use the same Pairing. To be settled by pairing from a second computer.
- Whether every Monitor presents the same IP Control certificate. If so, pinning proves little about which Monitor is answering. To be settled by comparing two Monitors.
- What the protocol's `brightness` setting (not Brightness, which the protocol calls `backlight`) is called in the Monitor's menu.
- Whether a Monitor in standby still answers IP Control, which decides how much Wake-on-LAN is needed.
- What a Monitor answers when a Pairing prompt is declined rather than approved.
