# SYK-02: Find Monitors on the local network

Status: ready-for-agent
Blocked by: SYK-01

## What to build

Nobody should have to look up an IP address. `sammy discover` lists the Monitors on the local network, and `sammy pair` without a host pairs with what it finds. An address given by hand keeps working, for networks that block discovery.

A Monitor's address can change. When a paired Monitor stops answering at its recorded address, SammyDeck looks for it on the network by its id and carries on at the new address.

## Acceptance criteria

- [x] `sammy discover` lists every Monitor found on the local network with its name, model and address, and marks the ones this computer is already paired with.
- [x] Samsung TVs that answer are listed too, marked as untested.
- [x] `sammy pair` without a host pairs with the only unpaired Monitor found, or asks which one when there are several.
- [x] A paired Monitor that moved to another address is found again by its id without pairing again, and the new address is recorded.
- [ ] Discovery works on macOS and Windows without extra software installed.
- [x] The fake Monitor can be discovered, so this is covered by automated tests.
- [x] Verified by hand against a real Monitor.

## Notes

On a ViewFinity S9 the Monitor announces itself over mDNS as `_samsungmsf._tcp` (instance name `uuid:<id>`) and over SSDP. The device-info endpoint on port 8001 answers without a Pairing and gives the id, name and model.

## Comments

**Implemented on `feature/SYK-02`.** The one open criterion: discovery is verified by hand on macOS, and on Windows only by the CI test job, where the fake Monitor announces itself on the loopback interface. Nobody has run it on a Windows machine against a real network yet. That belongs to the Windows pass in milestone 4.

Verified by hand on macOS, on a network with two ViewFinity S9s (one paired, one with IP Remote switched off) and a fake Monitor:

- `sammy discover` listed all three and marked the paired one.
- `sammy pair` without an address listed the unpaired Monitors and asked which one. Pairing with the one that has IP Remote off failed with the message that asks about IP Remote. Pairing with a real Monitor this way to the end, prompt and all, was not done: it would have replaced the Pairing in use.
- With the recorded address of the paired Monitor changed to one where nothing is, `sammy brightness` found the Monitor at its real address and recorded it. This was done with a stand-in token, so the call itself was then rejected; the last step, a successful call after the move, is covered by the tests only.

What a ViewFinity S9 (LS27C902PAUXUF) was seen to announce, and what the fake Monitor copies:

- Service `_samsungmsf._tcp`, instance name `uuid:<id>`, port 8001 (the device-info endpoint).
- TXT entries: `id`, `fn` (the name, HTML-escaped), `md=Samsung Smart TV`, `ve`, `remote`, `ic`, `se` (the device-info URL).
- A Monitor with IP Remote switched off still announces itself and still answers device info. It is listed like any other; pairing with it fails with the message that asks whether IP Remote is enabled.
- Both S9s answered a search within about 400 ms. A search listens for 1.5 s.

Decisions worth knowing about:

- The announcement only says where a device is. Who it is always comes from the device itself, over device info.
- A paired Monitor is looked for again by its id when a call ends in one of three ways: nothing answers at its address, something answers with another certificate, or something answers with the same certificate and rejects the access token. The issue only asked for the first. The other two are what a user with two Monitors sees when the network swaps their addresses, and the last one matters if all Monitors ship with the same certificate, which is still not known.
- An id is only a claim. What answers to a paired Monitor's id elsewhere is taken for that Monitor only if it presents the certificate pinned at pairing, and its address is recorded only after a call there has worked.
- The fake Monitor's announcement carries an `ipControlPort` entry: a fake serves IP Control on whatever port is free, while a real Monitor always uses 1516 and has no such entry. The search believes the entry only from this computer itself, so nothing else on the network gets to say which port an access token is sent to.
- The list of Monitors is now also written by commands that only read from a Monitor, when they find that it moved. Changes to the list therefore happen under a lock file (`monitors.lock`), so that `sammy` and the app cannot undo each other's changes.
- mDNS is done by the `mdns-sd` crate: pure Rust, no Bonjour or Avahi needed. On Windows the first search may make the firewall ask for permission; to be checked in milestone 4.
- With several Monitors found, `sammy pair` asks on standard error and reads the answer from standard input, so it can be scripted: `echo 2 | sammy pair`.

Found while verifying by hand: an unsigned `sammy` that was rebuilt since it stored a token makes macOS show a Keychain permission dialog, and the command waits silently behind it. Signed releases keep their identity and are not affected. For development, use `SAMMY_DECK_SECRETS=file`.
