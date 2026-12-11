# SYK-04: Produce an anonymous probe report

Status: ready-for-agent
Blocked by: SYK-03

## What to build

SammyDeck has only been run against one model. Owners of other models can tell the project what theirs supports: `sammy probe --report` prints what the Monitor answered with everything identifying removed, ready to paste into a GitHub issue. SammyDeck sends nothing anywhere itself (ADR-0001); sharing the report is the user's act.

`sammy probe --explore` goes further and tries a built-in list of method names the project does not know yet, read-only, to find Capabilities nobody has documented. Several of the ones known today were found this way.

## Acceptance criteria

- [ ] `sammy probe --report` prints the model code and, for each known method, whether it exists and the shape of its answer.
- [ ] The report contains no id, name, serial number, address, MAC address, network name or access token. A test proves this against a fake Monitor whose identifying values are known.
- [ ] `sammy probe --explore` tries the built-in list read-only and reports the methods that exist but are not yet Capabilities.
- [ ] Nothing is changed on the Monitor by either command.
- [ ] The README explains how to share a report.
