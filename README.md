# sammy-deck

Control Samsung smart monitors from your Mac or Windows PC, over your local network. No Samsung account, no cloud, no telemetry.

Samsung's smart monitors (ViewFinity S9, the M series) run Tizen and do not implement DDC/CI, the standard that lets a computer change a monitor's brightness. So the brightness keys do nothing, and the usual tools cannot help. These monitors do answer on the local network, and SammyDeck uses that.

SammyDeck is not affiliated with Samsung.

## Status

Early. What works today is the `sammy` command: finding monitors on the network, pairing, and reading or changing what a monitor reports (Brightness, picture, sound, input, power). It has been tried on one model, a ViewFinity S9 (LS27C902), where everything was read and Brightness, volume, mute and power were changed.

The desktop app has its first pieces. An icon in the macOS menu bar opens the Quick Panel, with a card for each paired monitor: Brightness, volume and mute, the input it is showing, and power. A right click on the icon opens the Deck, a window that finds the monitors on the network, pairs with one, and forgets one. It opens by itself while no monitor is paired. Its Settings page holds the language (English or Turkish) and launch at login. `.scratch/local-monitor-control/spec.md` describes where this is going.

## Install

There is a build for macOS 13 or later, for Apple silicon and Intel, on the [releases page](https://github.com/kaganmert/sammy-deck/releases). It is a pre-release: early, and one model of monitor, a ViewFinity S9, is all it has been run against. There is no Windows build to download yet.

1. Download the `.dmg` of the newest release, open it, and drag SammyDeck to Applications.
2. Open SammyDeck. macOS refuses the first time, because the app is not signed with an Apple Developer ID. Open **System Settings > Privacy & Security**, scroll down to Security, and click **Open Anyway** next to SammyDeck. On macOS 13 and 14 a right click on the app and **Open** does the same. Or take the mark macOS put on the download off it in a terminal: `xattr -dr com.apple.quarantine /Applications/SammyDeck.app`.
3. On the monitor, turn on **IP Remote**: Settings > All Settings > Connection > Network > Expert Settings > IP Remote. On some firmware it is under Settings > General > Network > Expert Settings.
4. SammyDeck is an icon in the menu bar, with no Dock icon. With no monitor paired yet its window, the Deck, opens at Add Monitor: pick your monitor and approve the prompt on it with its remote. After that, a click on the icon opens the Quick Panel.

From macOS 15 on, macOS asks whether SammyDeck may find devices on your local network. It has to: that is the only way it reaches a monitor.

What an unsigned app costs you:

- **The Keychain asks again after every update.** SammyDeck keeps each monitor's access token in your Keychain. To the Keychain every unsigned build is a different app, so macOS asks for your password when a build reads a token that another one stored: once for each paired monitor after every update, and Always Allow lasts until the next one. The same happens between the app and `sammy`, when one reads a token the other stored.
- **Updates are by hand.** Download the new `.dmg` and replace the app. Switch launch at login off before you move or delete the app.

What does not work yet:

- The Deck shows what a monitor is and lets you forget it, and nothing of what it can do. The Quick Panel has Brightness, volume and mute, input and power; the `sammy` command, built from this repository, reaches the rest.
- The input can only be changed to inputs SammyDeck has seen that monitor on.
- The brightness keys and keyboard shortcuts.
- A monitor that has been off for hours may show as Unreachable instead of Off, and then cannot be turned on from here. Whether that happens is not known yet.
- Updating from inside the app, and Windows.

## The `sammy` command

On the monitor, turn on **IP Remote** first, as under Install above.

```sh
cargo build -p sammy-deck-cli        # builds target/debug/sammy

sammy discover                       # the monitors on your network
sammy pair                           # then approve the prompt on the monitor with its remote
sammy brightness                     # show Brightness
sammy brightness 20                  # set it
sammy brightness +5                  # step it up; -5 steps down
sammy brightness 30 --monitor desk   # only the monitor whose name contains "desk"
sammy probe                          # what else your monitor can do, and the command for each
sammy status                         # everything it reports, at a glance
sammy mute on                        # a switch takes on or off
sammy game-mode Off                  # a choice takes one of the monitor's own words
sammy tint --to -2                   # a negative value needs --to, since -2 alone means two steps down
sammy list                           # paired monitors
sammy forget desk                    # forget a pairing
```

`sammy pair` pairs with the monitor it finds on the network and asks which one if there are several. If your network blocks discovery, give the address: `sammy pair 192.168.1.50`. A monitor's address can change; `sammy` then finds the monitor again on its own.

Brightness is on the monitor's own scale of 0 to 50, the number its on-screen menu shows. With several paired monitors a command applies to all of them unless `--monitor` narrows it. Add `--json` for machine-readable output.

### Everything else the monitor can do

SammyDeck calls each thing a monitor can report or change a Capability, and keeps no list of which model has which. `sammy probe` asks your monitor, without changing anything on it, and lists the Capabilities it answered to, under the names Samsung's English menus use. Each of those is a command: `sammy contrast` shows it, `sammy contrast 45` changes it.

- A number outside a Capability's range is refused before anything is sent.
- "Unavailable right now" means the monitor has the Capability but will not report or change it at the moment. Some only exist in certain picture modes or on certain inputs.
- For a Capability that takes a word (`picture-mode`, `input`, `sound-mode`), the monitor will not say which words it accepts. `sammy` knows a few, remembers every one it sees your monitor report or accept, and passes any other word on for the monitor to accept or refuse. It never tries values on its own to find out.

How much of this has been confirmed on a real monitor, a ViewFinity S9:

- 22 Capabilities have reported a value. Four more (`color-tone`, `local-dimming`, `peak-brightness`, `film-mode`) only ever answered that they are unavailable. `color-space` has done both, at different moments.
- Only Brightness has been changed, and only its range of 0 to 50 is confirmed.
- The other ranges, and the words `sammy` offers before it has learned any, are the ones Samsung's menus use. If your monitor reports a value outside one of these ranges, `sammy` shows it and declines to step it.
- Some names are guesses: `shadow-detail` (the protocol only calls it `brightness`), `sound-output`, `color-space`, and the four that were unavailable.

If a command is refused, or a range or a name is wrong on your monitor, that is worth an issue.

### Tell the project about your monitor

SammyDeck has been run against one model. If yours is another, a probe report tells the project what it has:

```sh
sammy probe --report      # what your monitor answers to everything SammyDeck knows to ask
sammy probe --explore     # the same, and it also tries names nobody has documented yet
```

Neither sends anything anywhere: the report is printed in your terminal and that is all. To share it, paste it into a [new probe report issue](https://github.com/kaganmert/sammy-deck/issues/new?template=probe-report.yml).

The report is made to be safe to post. It holds the model code (which names the product, not your unit), the names of the methods, and for each one whether your monitor has it and the shape of its answer: `{"backlight": number}`, never the number. Nothing your monitor answered with is in it, so neither is its name, id, serial number, address, MAC address, network name or access token. What `sammy` says when a monitor cannot be reported leaves all of that out as well. It looks like this:

```text
SammyDeck probe report
SammyDeck: 0.1.0
Model: LS27C902PAUXUF

Known methods:
  backlightControl   {"backlight": number}
  colorToneControl   error -32002
  ...

Explored: 3 of 50 other method names exist:
  artModeControl     error -32002
  ...
```

It is short, so read it before you post it. The one thing SammyDeck cannot rule out is a monitor that uses a value as the *name* of a field, in an answer nobody has seen yet. Only names that look like the protocol's own (`backlight`, `pictureMode`) are kept and the rest become `<field>`, which stops addresses, serial numbers and most names people give things. A single lower-case word would get through.

What the two commands do to your monitor:

- `--report` asks for exactly what `sammy probe` asks for. It changes nothing.
- `--explore` then calls each name on its list the same way: with the access token and nothing else. On every method known so far that reads a value or is refused, and SammyDeck sends nothing that could set one. What an undocumented method does with such a call cannot be known before it is tried, though. So the list only holds names of things a monitor has or is, never of things it does: methods SammyDeck knows of that press a remote key or step the volume are deliberately left off it.

## Security

SammyDeck assumes the network your monitor is on is one you trust.

- A monitor hands out an access token when someone approves the pairing prompt on its screen. SammyDeck keeps that token in the operating system's credential store (Keychain on macOS, Credential Manager on Windows).
- The monitor serves its control protocol over TLS with a certificate no public authority vouches for. SammyDeck remembers the certificate it saw while pairing and afterwards sends the token only to a peer presenting the same one. It is not yet known whether every monitor ships with the same certificate; if they do, this proves that the peer is a Samsung monitor, not that it is yours.
- Anyone on the same network who can approve a prompt on the monitor's screen can pair with it. That is Samsung's design, and SammyDeck does not make it stronger.

## Layout

```
src/                  React + TypeScript frontend (Vite, Tailwind, shadcn/ui)
src/bindings.ts       Generated typed client for the Rust commands. Do not edit.
src/preview.ts        The Quick Panel and the Deck in a browser, with a stand-in for the Rust side
src-tauri/            Tauri shell: the menu bar icon, the windows, and the commands exposed to the frontend
crates/core/          Everything that talks to a monitor, independent of Tauri
crates/cli/           The sammy command
crates/fake-monitor/  A stand-in monitor for tests and for development without the hardware
Cargo.toml            Cargo workspace (src-tauri + crates/*)
GLOSSARY.md           The project's vocabulary
docs/adr/             Decisions and why they were made
```

`src-tauri` is a thin bridge: a command takes its arguments, calls into `crates/core`, and returns the result. Keep logic in `crates/core` so it can be tested without the app. What the Quick Panel and the Deck show and do is in `crates/core` too (`QuickPanel`, `Deck`, `Settings`), tested against the fake monitor; the interface draws it and follows the pointer.

## Requirements

- Rust 1.92 or newer (`rustup`)
- Node 24 and pnpm 11
- macOS: Xcode. Windows: Microsoft C++ Build Tools and WebView2.

## Commands

| Command | What it does |
| --- | --- |
| `pnpm install` | Install frontend dependencies |
| `pnpm tauri dev` | Run the app with hot reload |
| `pnpm tauri build` | Build the installer for the current platform |
| `cargo test --workspace` | Run Rust tests and regenerate `src/bindings.ts` |
| `pnpm bindings` | Regenerate `src/bindings.ts` only |
| `pnpm typecheck` | Type-check the frontend |

## Developing without a monitor

The tests run against a fake monitor that answers the way a real ViewFinity S9 was observed to, quirks included. You can run it on its own and point `sammy` at it:

```sh
cargo run -p sammy-deck-fake-monitor     # listens on 127.0.0.1, approves every pairing

# in another terminal
export SAMMY_DECK_CONFIG_DIR=/tmp/sammy-dev SAMMY_DECK_SECRETS=file
cargo run -p sammy-deck-cli -- discover
cargo run -p sammy-deck-cli -- pair 127.0.0.1
cargo run -p sammy-deck-cli -- brightness 40
cargo run -p sammy-deck-cli -- probe
```

The fake monitor announces itself the way a real one does, so `discover` lists it next to whatever real monitors are on your network.

`SAMMY_DECK_CONFIG_DIR` keeps this away from your real pairings. `SAMMY_DECK_SECRETS=file` stores access tokens in a plain file in that directory instead of the credential store, which would otherwise ask for permission again after every rebuild of an unsigned binary. Do not use it for a real monitor's token.

`SAMMY_DECK_MDNS_PORT` makes `sammy` look for monitors on another mDNS port than the standard 5353. Real monitors only answer on the standard one. The tests use this to give every test a network of its own.

The fake monitor has every Capability that answered on the S9, starting at the values the S9 reported (Brightness aside, which starts at 25). Which values it accepts when written to is made up, since only Brightness was ever written on the real one.

If your monitor behaves differently from the fake one, that is worth an issue: the fake is only as good as the one monitor it was modelled on.

### The app without a monitor

The app honours the same variables, so with the fake monitor running:

```sh
SAMMY_DECK_CONFIG_DIR=/tmp/sammy-dev SAMMY_DECK_SECRETS=file pnpm tauri dev
```

With no monitor paired there, the Deck opens by itself at Add Monitor; later it is behind a right click on the icon in the menu bar, under Open Deck. Add Monitor lists the fake monitor, and pairing with it is approved at once, since nobody sits in front of it.

Launch at login registers the program that is running. From `pnpm tauri dev` that is the development build, which shows nothing without its dev server, so try it from a built app (`pnpm tauri build`) and switch it off there before you delete that app. On macOS it is a Launch Agent of yours, `~/Library/LaunchAgents/com.kaganmert.sammydeck.plist`. A development build keeps an entry of its own, `com.kaganmert.sammydeck.dev.plist`, so its switch says nothing about an installed SammyDeck and changes nothing for it.

Click the icon in the menu bar. Dragging a slider changes the fake monitor, and `sammy brightness 10` in the other terminal shows up in the open panel within a few seconds. `sammy power off` there makes the card say Off; stopping the fake monitor makes it say Unreachable.

To work on how the Quick Panel looks without the app at all, run `pnpm dev` and open `http://localhost:1420/preview.html` in a browser. A stand-in answers for the Rust side. `?show=off`, `unreachable`, `ended`, `problem`, `partly`, `greyed`, `asking`, `none` and `unreadable` show the panel's other states. `?window=deck` shows the Deck, and there `&show=add`, `none`, `settings`, `forget`, `waiting`, `paired`, `offer`, `ipRemoteOff` and `notApproved` show its other pages. `&in=tr` shows either in Turkish.

## Adding a command

1. Put the logic in `crates/core`, with tests.
2. Add a `#[tauri::command]` function in `src-tauri/src` that calls it (in `lib.rs`, or in the module of the window or the page it belongs to), and list it in `collect_commands![...]` in `lib.rs`.
3. Run `pnpm bindings`, then call it from the frontend as `commands.yourCommand(...)`.

## Builds

Windows installers cannot be built on macOS. CI (`.github/workflows/ci.yml`) builds a universal macOS bundle and a Windows x64 installer on every push and attaches them to the workflow run. No certificate signs them; the macOS app is signed ad hoc. CI also runs the tests of everything that talks to a monitor on Windows.

### Releasing

The version is in one place, `version` under `[workspace.package]` in `Cargo.toml`; the app, `sammy` and the probe report all say that one.

1. Set the version there, run `cargo check` so that `Cargo.lock` follows, and merge that.
2. Tag the commit it ended up in with `v` and the version, and push the tag: `git tag v0.1.0-alpha.1 && git push origin v0.1.0-alpha.1`.

`.github/workflows/release.yml` then builds the universal macOS app and publishes it as a GitHub release for the tag, marked as a pre-release when the version has a pre-release part (`-alpha.1`). It refuses a tag that is not on a commit of `main`, and one that is not the version in `Cargo.toml` (`.github/scripts/check-release-tag.sh`). The release stays a draft until the app is attached to it. The app is signed ad hoc, which is what lets macOS open it at all on Apple silicon; it is not signed with a Developer ID or notarized.

On Windows only the setup program is built (`src-tauri/tauri.windows.conf.json`): an `.msi` cannot carry a version whose pre-release part is not a number.
