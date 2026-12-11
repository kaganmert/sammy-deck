# SYK-01: Pair with a Monitor and set its Brightness from the command line

Status: ready-for-agent

## What to build

The thinnest slice that goes all the way from a terminal to a real Monitor: `sammy pair <host>` creates a Pairing, and `sammy brightness` reads and changes Brightness. It establishes the pieces everything later stands on: the IP Control client with certificate pinning, the store of Pairings shared by the CLI and the app, and a fake Monitor that automated tests run against.

The Monitor's address is given by hand in this slice. Finding Monitors on the network is SYK-02.

## Acceptance criteria

- [x] `sammy pair <host>` asks the Monitor for a Pairing, waits for the prompt on its screen to be approved, and records the Monitor's id, name, model, address and certificate.
- [x] The access token is kept in the operating system's credential store. `SAMMY_DECK_SECRETS=file` keeps it in a file in the configuration directory instead, for tests and development.
- [x] `sammy brightness` shows Brightness on the Monitor's own scale of 0 to 50; `sammy brightness 20` sets it; `sammy brightness +5` and `-5` step it from its current value and stop at either end.
- [x] With several paired Monitors, a command applies to all of them unless `--monitor` narrows it by part of a name or by id. One Monitor failing does not stop the others.
- [x] `sammy list` shows the paired Monitors and `sammy forget <monitor>` removes a Pairing.
- [x] `--json` prints machine-readable output.
- [x] After pairing, IP Control is only spoken to a peer presenting the certificate seen while pairing, and the access token is never sent to any other.
- [x] A declined Pairing, a Monitor that no longer accepts the Pairing, a changed certificate, and an address where nothing answers each produce a message that says what happened and what to do.
- [x] A fake Monitor reproduces the behaviour observed on a real S9 closely enough that the tests fail when the client stops matching it. It can also be run on its own for development without the hardware.
- [x] Verified by hand against a real ViewFinity S9.

## Comments

**Implemented on `feature/SYK-01`.** Notes for whoever works on the protocol next, all observed on a ViewFinity S9 (LS27C902PAUXUF) and built into the fake Monitor:

- The Monitor's HTTP server matches header names by exact spelling. `accept:` or `content-length:` gets an empty 400; it has to be `Accept:` and `Content-Length:`. The first version of the client passed every test against the fake and failed against the real Monitor for this reason, so the fake's IP Control endpoint is now a hand-written HTTP server that sees header names as sent.
- A missing or unknown access token is answered with a bare `{"code": -32700, "message": "Parse error"}`, not with the `-32010` other projects document. The client treats both as a rejected Pairing.
- Pairing with `sammy` made the token of an earlier pairing, from another program on the same computer, stop working. Seen once. Whether a pairing from a different computer does the same is not known; the fake Monitor assumes it does. This matters for the two-computer setup in the spec, which assumed each computer could hold its own Pairing.
- IP Control is TLS 1.2 only, with an RSA-2048 certificate issued by "Samsung IP Control G2", valid 2019 to 2069.
- Not verified on hardware: what the Monitor answers when the Pairing prompt is declined. The client treats any error or a missing token in the answer as a declined Pairing.
