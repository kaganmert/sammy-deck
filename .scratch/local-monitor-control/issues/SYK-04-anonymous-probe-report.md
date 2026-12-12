# SYK-04: Produce an anonymous probe report

Status: ready-for-agent
Blocked by: SYK-03

## What to build

SammyDeck has only been run against one model. Owners of other models can tell the project what theirs supports: `sammy probe --report` prints what the Monitor answered with everything identifying removed, ready to paste into a GitHub issue. SammyDeck sends nothing anywhere itself (ADR-0001); sharing the report is the user's act.

`sammy probe --explore` goes further and tries a built-in list of method names the project does not know yet, read-only, to find Capabilities nobody has documented. Several of the ones known today were found this way.

## Acceptance criteria

- [x] `sammy probe --report` prints the model code and, for each known method, whether it exists and the shape of its answer.
- [x] The report contains no id, name, serial number, address, MAC address, network name or access token. A test proves this against a fake Monitor whose identifying values are known.
- [x] `sammy probe --explore` tries the built-in list read-only and reports the methods that exist but are not yet Capabilities.
- [x] Nothing is changed on the Monitor by either command.
- [x] The README explains how to share a report.

## Comments

Implemented on `feature/SYK-04`. All criteria are met.

What keeps a report anonymous is one rule: **no value a Monitor answered with is in it.** It holds the model code, the names of methods, the names of the fields in their answers, the kind of value in each field (`number`, `string`, `boolean`, `null`, a list, an object) and JSON-RPC error codes. Leaving out only the values known to identify would not have been enough: an Input can be renamed by its owner, and a method nobody has documented can answer with anything.

- The model code is the one value that is kept. It comes from device info at pairing time and names the product and the region it was sold in, not the unit.
- A field name is the Monitor's too. An object keyed by data (by an address, say) would carry values as names, so a name that does not look like a protocol field name (ASCII letters, digits and underscores, starting with a letter, at most 40 long) is replaced by `<field>`. A plain word used as a key would get through. The README says so and asks the user to read the report before posting it.
- Error codes are reported; error messages are not, since they are text the Monitor wrote.
- The report does not say which Monitor it is about, as text or as JSON. With several paired Monitors there is one report after another. This is the one `sammy` output without a name and an id.
- `--explore` implies `--report`. The hint about sharing goes to standard error, so that standard output is the report and nothing else.
- A GitHub issue form (`.github/ISSUE_TEMPLATE/probe-report.yml`) takes the report as preformatted text.

The proof asked for is in `crates/cli/tests/sammy.rs`: a fake Monitor with a known id and name, an Input renamed to its owner's name, and an undocumented method that answers with a MAC address, a network name, an IP address and a serial number. Neither stream of `sammy probe --explore`, as text or as JSON, contains any of them, nor the access token or the address `sammy` holds. A third test checks that `sammy` does print these values elsewhere, so the first two cannot pass by accident.

About exploring:

- Every method is called with the access token and nothing else. On the known methods that reads a value or is refused for want of a parameter. Nothing guarantees an undocumented method behaves the same, so the built-in list only holds names of things a Monitor has or is, never of things it does, and a test refuses names that sound like actions (reset, restart, update, launch and so on). `remoteKeyControl`, `volumeUpDnControl` and `channelUpDnControl` are on the list because a ViewFinity S9 was seen to refuse them without a parameter.
- All names beyond the six seen on the S9 are guesses from Samsung's menus. A wrong guess costs one "Method not found".
- Exploring only reports. It does not turn what it finds into Capabilities; that takes knowing what the method means.

Verified by hand on macOS against a ViewFinity S9 (LS27C902PAUXUF):

- `sammy probe --explore` printed the report. `sammy status` before and after was identical.
- The report and the hint were searched for the Monitor's id, name, the words of its name and its address, and for anything shaped like an IP or a MAC address. None was there.
- Exploring found a method that was not known: `colorBoosterControl`, which answered `-32002`. It is now in the fake Monitor with the others the S9 has.

Seen on the S9 on the way, and not acted on here:

- `colorSpaceControl` answered `{"colorSpace": "Auto"}` in one run and `-32002` a minute later. So "unavailable right now" does change from moment to moment, and Auto is a value of Color Space.
- `pictureModeControl` answered `Movie`, where it had answered `Gen_327714` the day before. So picture modes have readable names as well, and both are worth shipping as candidates.

Not verified: Windows beyond the tests CI runs there; any model other than the S9, which is what the report is for.
