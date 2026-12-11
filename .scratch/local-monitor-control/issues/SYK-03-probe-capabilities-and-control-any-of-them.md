# SYK-03: Probe a Monitor's Capabilities and read or change any of them

Status: ready-for-agent
Blocked by: SYK-01

## What to build

Brightness stops being special. SammyDeck learns which Capabilities a Monitor answers by asking it, read-only, and from then on any of them can be read or changed: `sammy status` shows them all, `sammy <capability>` shows one, `sammy <capability> <value>` changes it. See ADR-0003 for why there are no per-model tables and why SammyDeck never writes a trial value on its own.

Each Capability has a kind that decides how it is shown and what it accepts: a range, an on/off, or a choice. For a choice the Monitor will not say which values exist, so SammyDeck remembers every value it sees the Monitor report or accept.

## Acceptance criteria

- [ ] `sammy probe` asks the Monitor which Capabilities it answers, without changing anything, and remembers the result per Monitor.
- [ ] `sammy status` shows the current value of every Capability the Monitor has.
- [ ] `sammy <capability>` reads one and `sammy <capability> <value>` changes it, for every kind. Ranges also take `+N` and `-N`.
- [ ] Capabilities are named as the Monitor's English on-screen menu names them. `sammy brightness` keeps working exactly as before.
- [ ] A value outside a range is refused before it reaches the Monitor.
- [ ] Values a choice has been seen to hold or accept are remembered and offered.
- [ ] A Capability the Monitor has but refuses right now (some settings are unavailable in some picture modes) is reported as unavailable, not as missing.
- [ ] The fake Monitor has the Capabilities observed on a real S9, with the same answers.
- [ ] Verified by hand against a real Monitor.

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
