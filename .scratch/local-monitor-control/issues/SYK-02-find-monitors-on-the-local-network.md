# SYK-02: Find Monitors on the local network

Status: ready-for-agent
Blocked by: SYK-01

## What to build

Nobody should have to look up an IP address. `sammy discover` lists the Monitors on the local network, and `sammy pair` without a host pairs with what it finds. An address given by hand keeps working, for networks that block discovery.

A Monitor's address can change. When a paired Monitor stops answering at its recorded address, SammyDeck looks for it on the network by its id and carries on at the new address.

## Acceptance criteria

- [ ] `sammy discover` lists every Monitor found on the local network with its name, model and address, and marks the ones this computer is already paired with.
- [ ] Samsung TVs that answer are listed too, marked as untested.
- [ ] `sammy pair` without a host pairs with the only unpaired Monitor found, or asks which one when there are several.
- [ ] A paired Monitor that moved to another address is found again by its id without pairing again, and the new address is recorded.
- [ ] Discovery works on macOS and Windows without extra software installed.
- [ ] The fake Monitor can be discovered, so this is covered by automated tests.
- [ ] Verified by hand against a real Monitor.

## Notes

On a ViewFinity S9 the Monitor announces itself over mDNS as `_samsungmsf._tcp` (instance name `uuid:<id>`) and over SSDP. The device-info endpoint on port 8001 answers without a Pairing and gives the id, name and model.
