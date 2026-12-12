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

What keeps a report anonymous is one rule: **no value a Monitor answered with is in it.** It holds the model code, the names of methods, the shape of their answers (the names of the fields, and whether each holds a `number`, a `string`, a `boolean`, `null`, a list or an object) and JSON-RPC error codes. Leaving out only the values known to identify would not have been enough: an Input can be renamed by its owner, and a method nobody has documented can answer with anything.

- The model code is the one value that is passed on. It comes from device info at pairing time and names the product and the region it was sold in, not the unit. Something that does not look like a model code is replaced by `<unreadable>`.
- A field name is the Monitor's too. An object keyed by data (by an address, say) would carry values as names. Every field seen so far is a lowerCamelCase word, so only that is kept: a lower-case letter, letters, at most two digits. Anything else becomes `<field>`. That stops addresses with or without separators, serial numbers and capitalised or hyphenated names. A single lower-case word used as a key would get through; the README says so and asks the user to read the report before posting it.
- Error codes are reported; error messages are not, since they are text the Monitor wrote.
- An answer that is not an IP Control result at all is reported as `unreadable`, and is not kept anywhere: the error that carries it stops inside the core.
- A method that answers the way a Monitor answers an unknown access token (`-32700`) is reported as `rejected` once a read of Brightness has shown that the token is still accepted. Without that check one such method would end the report as a rejected Pairing.
- The report does not say which Monitor it is about, as text or as JSON. With several paired Monitors there is one report after another. A Monitor that cannot be reported is left out with one of three fixed sentences that name nothing ("A Monitor did not answer and is left out."), and `sammy status` is pointed to for the rest. This is the one `sammy` command whose two streams are both fit to paste.
- `--explore` implies `--report`. The hint about sharing goes to standard error, and only when there is a report.
- A GitHub issue form (`.github/ISSUE_TEMPLATE/probe-report.yml`) takes the report as preformatted text.

The proof asked for is in `crates/cli/tests/sammy.rs`: a fake Monitor with a known id and name, an Input renamed to its owner's name, an undocumented method that answers with a MAC address, a network name, an IP address and a serial number, and another that answers with a bare string. Neither stream of `sammy probe --explore`, as text or as JSON, contains any of them, nor the access token or the address `sammy` holds. The same tests assert that both methods were reached and reported, so they cannot pass by the values never having been asked for, and a further test checks that `sammy` does print the id and the Input elsewhere. Another test stops one of two Monitors and checks that what is said about it names neither.

About exploring:

- Every method is called with the access token and nothing else. The report code can only reach the Monitor through a call that takes no value to set. The fake Monitor records every parameter it is sent besides the token, on any method, and the tests assert that exploring sends none.
- On the known methods such a call reads a value. Nothing guarantees an undocumented method behaves the same, so the built-in list only holds names of things a Monitor has or is, never of things it does, and a test refuses names that sound like actions. For that reason `remoteKeyControl`, `volumeUpDnControl` and `channelUpDnControl` are not on it, although a ViewFinity S9 has them: the S9 refuses them without a parameter, and another model may not.
- All names beyond the three seen on the S9 are guesses from Samsung's menus. A wrong guess costs one "Method not found".
- Exploring only reports. It does not turn what it finds into Capabilities; that takes knowing what the method means.

Verified by hand on macOS against a ViewFinity S9 (LS27C902PAUXUF):

- `sammy probe --explore` printed the report. `sammy status` before and after was identical.
- The report and the hint were searched for the Monitor's id, name, the words of its name and its address, and for anything shaped like an IP or a MAC address. None was there.
- Exploring found a method that was not known: `colorBoosterControl`, which answered `-32002`. It is now in the fake Monitor with the others the S9 has.

The first hand run was made with a list that still held the three action methods; the S9 refused each with `-32602`, as it had before. They were taken off the list after review, and the run was repeated with the branch as it stands: 3 of 50 names exist (`artModeControl`, `directChannelControl`, `colorBoosterControl`, each `-32002`), `sammy status` before and after was identical, and the same search of both streams found nothing.

Seen on the S9 on the way, and not acted on in the code:

- `colorSpaceControl` answered `{"colorSpace": "Auto"}` in one run and `-32002` a minute later. So "unavailable right now" does change from moment to moment, and Auto is a value of Color Space. The README's count of what the S9 has reported was corrected for this; the list of Capabilities and the fake Monitor were not touched.
- `pictureModeControl` answered `Movie`, where it had answered `Gen_327714` the day before. So picture modes have readable names as well, and both are worth shipping as candidates.

Not verified: Windows beyond the tests CI runs there; any model other than the S9, which is what the report is for.

Left as it is: `sammy probe --report --monitor <no such name>` answers like every other command, with the names of the paired Monitors. Nothing has been reported at that point.
