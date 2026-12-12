# SYK-03: Probe a Monitor's Capabilities and read or change any of them

Status: ready-for-agent
Blocked by: SYK-01

## What to build

Brightness stops being special. SammyDeck learns which Capabilities a Monitor answers by asking it, read-only, and from then on any of them can be read or changed: `sammy status` shows them all, `sammy <capability>` shows one, `sammy <capability> <value>` changes it. See ADR-0003 for why there are no per-model tables and why SammyDeck never writes a trial value on its own.

Each Capability has a kind that decides how it is shown and what it accepts: a range, an on/off, or a choice. For a choice the Monitor will not say which values exist, so SammyDeck remembers every value it sees the Monitor report or accept.

## Acceptance criteria

- [x] `sammy probe` asks the Monitor which Capabilities it answers, without changing anything, and remembers the result per Monitor.
- [x] `sammy status` shows the current value of every Capability the Monitor has.
- [x] `sammy <capability>` reads one and `sammy <capability> <value>` changes it, for every kind. Ranges also take `+N` and `-N`.
- [x] Capabilities are named as the Monitor's English on-screen menu names them. `sammy brightness` keeps working exactly as before. (Some names are guesses, and three edge cases of `sammy brightness` changed; see Comments.)
- [x] A value outside a range is refused before it reaches the Monitor. (Only the range of Brightness is confirmed; see Comments.)
- [x] Values a choice has been seen to hold or accept are remembered and offered.
- [x] A Capability the Monitor has but refuses right now (some settings are unavailable in some picture modes) is reported as unavailable, not as missing.
- [x] The fake Monitor has the Capabilities observed on a real S9, with the same answers.
- [x] Verified by hand against a real Monitor. (Reads, and writing Brightness. Nothing else was written; see Comments.)

## Notes

Methods that answered on a ViewFinity S9 (LS27C902PAUXUF) when read with an access token and no other parameter:

| Method | Answer |
| --- | --- |
| `backlightControl` | `{"backlight": 35}` |
| `contrastControl` | `{"contrast": 50}` |
| `brightnessControl` | `{"brightness": 0}` (not Brightness; menu name to be confirmed) |
| `sharpnessControl` | `{"sharpness": 10}` |
| `colorControl` | `{"color": 25}` |
| `tintControl` | `{"tint": 0}` |
| `pictureModeControl` | `{"pictureMode": "Gen_327714"}` |
| `pictureSizeControl` | `{"pictureSize": "16:9"}` |
| `gameModeControl` | `{"gameMode": "Off"}` |
| `contrastEnhancerControl` | `{"contrastEnhancer": "Off"}` |
| `autoMotionPlusControl` | `{"autoMotionPlus": "Off"}` |
| `digitalCleanViewControl` | `{"digitalCleanView": "Off"}` |
| `brightnessOptimizationControl` | `{"brightnessOptimization": "Off"}` |
| `motionLightingControl` | `{"motionLighting": "Off"}` |
| `autoPowerOffControl` | `{"autoPowerOff": "4H"}` |
| `directVolumeControl` | `{"volume": 15}` |
| `muteControl` | `{"mute": "muteOff"}` |
| `soundModeControl` | `{"soundMode": "Standard"}` |
| `speakerSelectControl` | `{"speakerSelect": "Internal"}` |
| `inputSourceControl` | `{"inputSource": "Display Port"}` |
| `powerControl` | `{"power": "powerOn"}` |

These exist but answered `-32002 Server error` when read: `colorToneControl`, `colorSpaceControl`, `localDimmingControl`, `peakBrightnessControl`, `filmModeControl`, `artModeControl`, `directChannelControl`. These exist and need a parameter (`-32602 Invalid params`): `remoteKeyControl`, `volumeUpDnControl`, `channelUpDnControl`.

A method that does not exist answers `-32601 Method not found`, which is what makes probing reliable.

The ranges of the picture settings and the menu name of `brightness` are not known yet. Finding them means changing settings on a real Monitor while someone watches its menu, so it needs the Monitor's owner.

## Comments

Implemented on `feature/SYK-03`. All criteria are met, with the limits below.

Verified by hand on macOS against a ViewFinity S9 (LS27C902PAUXUF), **reads only, plus Brightness**:

- `sammy probe` found 26 Capabilities, five of them unavailable right now, and changed nothing.
- `sammy status` showed the same values the table above lists.
- `sammy mute`, `sammy input`, `sammy power`, `sammy picture-mode` read their values; `sammy color-tone` said unavailable.
- `sammy brightness -1` then `+1` went 35, 34, 35.
- `sammy sharpness 21` was refused without a request.

After the review changes below, checked again on the same Monitor: `sammy status` saw that the remembered probe was from before it recorded what it asked for and probed again; `sammy brightness -1` then `sammy brightness --to 35` went 34, 35; `sammy tint --to -16` was refused without a request. The answer carried in a refusal, the step guard and the unread answer were only exercised against the fake Monitor: reaching them on a real one means a write the Monitor refuses.

Not verified, because it means changing settings on a real Monitor while its owner watches the menu:

- **Writing anything but Brightness.** That a write uses the same method and field as the read, as it does for Brightness, is an assumption for every other Capability.
- **The ranges.** Contrast 0 to 50, Sharpness 0 to 20, Color 0 to 50, Tint -15 to 15, Volume 0 to 100 are the ranges Samsung's menus use. Only Brightness 0 to 50 was confirmed. A range that is too narrow here refuses a value the Monitor would take.
- **Shadow Detail.** The protocol's `brightness` is taken to be what the menu calls Shadow Detail, with a range of -5 to 5. Both the name and the range are guesses.
- **The shipped choice values** beyond the one the S9 reported (Game Mode On and Auto, Contrast Enhancer Low and High, Auto Power Off Off, 6H and 8H, Brightness Optimization and Motion Lighting On). They are offered, not enforced: any word is passed on.
- **`powerOff` and `muteOn`.** Only `powerOn` and `muteOff` were seen. The other halves are spelled by analogy. Whether a Monitor still answers IP Control after `powerOff` is for the power-on work in milestone 2.
- **The menu names** of the five Capabilities that were unavailable, and of `speakerSelect` (Sound Output).
- **Windows**, beyond the tests CI runs there.

Decisions worth knowing about:

- One list in the core (`Capability::all()`) holds every Capability SammyDeck knows how to ask for: key, menu name, kind, method and field. Probing finds which of them a Monitor has. There is still no per-model table (ADR-0003).
- Missing and unavailable are told apart by the answer: "Method not found" means the Monitor does not have the Capability; any other error on a read means it has it and will not report it now. A write that the Monitor answers with an error is reported as refused, with the values known to work.
- What is learned about a Monitor lives in `learned.json` next to `monitors.json`: the keys it had when last probed, and the choice values seen. No secrets. Forgetting the Pairing removes it. `sammy status` probes first if that was never done, and afterwards only asks for what the Monitor has.
- A choice typed in another case than the Monitor was seen to use (`auto` for `Auto`) is sent the way the Monitor words it. The values SammyDeck ships with do not count for this: their spelling is a guess until the Monitor reports or accepts it, and a guess must not replace what was typed.
- A leading sign means steps, so a negative value is set with an option: `sammy tint --to -2`. An earlier `=-2` form was dropped: zsh, the default shell on macOS, expands a word that starts with `=`.
- A step is only taken from a value that is on the expected scale. Most scales are guesses, and clamping a value that is off one would throw the Monitor to the end of the guess. `sammy` reports the value and moves nothing.
- An answer SammyDeck cannot read (a word for a switch that is neither its on nor its off, say) is shown as it came, and does not stop `sammy probe` or `sammy status`.
- The Monitor says no to a write in the same words whether it minds the value or the moment. After a refused write SammyDeck reads the Capability once: if that read is refused too, the Capability is unavailable; otherwise the value was refused, and the message carries what the Monitor answered.
- A remembered probe lists what the Monitor was asked for. A later release that knows more Capabilities sees that it never asked for them, and probes again.
- `sammy brightness` differs from before in three edge cases. A Monitor that answers a Brightness read with an error other than a rejected token is now shown as unavailable instead of failing. A Brightness the Monitor reports above 50 is shown as it is, and a step from there is declined. The error texts name the Capability instead of the protocol method.
- Every Capability is its own command, generated from the list, so `sammy brightness` is no longer special. The commands are listed apart from the others in `sammy --help`.
- `artModeControl` and `directChannelControl` exist on the S9 but are not Capabilities yet: nothing is known about them beyond that they refuse a read. The three methods that need a parameter (remote keys, volume and channel up/down) are actions, not values; they belong to the remote-control work.
- The fake Monitor accepts made-up values on writes (ranges as above, short word lists for choices) and answers a value it does not accept with a server error. Neither was observed.

Left for later:

- `PairedClient::brightness`, `set_brightness` and `step_brightness`, and the `Brightness` type, are now thin wrappers that only the SYK-01 tests use. They can go once those tests speak in Capabilities.
- `store.rs` holds the Pairings, what was learned, and the reading and changing of Capabilities. It wants splitting before the app adds to it.
