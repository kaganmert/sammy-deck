# SYK-07: Find, pair and forget Monitors in the Deck

Status: ready-for-agent
Blocked by: SYK-06

## What to build

Setting SammyDeck up without a terminal. The Deck window opens for the first time, holding the Monitors: a sidebar with each paired Monitor and Add Monitor. A Monitor's page says what it is and lets the user forget it. Add Monitor finds Monitors on the network and pairs with the one chosen.

The Capabilities on a Monitor's page come in milestone 3, and Settings in SYK-08.

## Acceptance criteria

- [ ] A right click on the menu bar icon opens a menu with Open Deck and Quit.
- [ ] Open Deck opens the Deck window in front of the other windows, although SammyDeck has no Dock icon. If this cannot be made reliable, stop and report: showing a Dock icon while the Deck is open is the user's decision.
- [ ] The sidebar lists each paired Monitor, then Add Monitor.
- [ ] A Monitor's page shows its name, model and address, and a Forget button that asks before it forgets, since pairing again needs the remote.
- [ ] Add Monitor lists the Monitors found on the network, marks the ones already paired, and marks Samsung TVs as untested.
- [ ] Choosing one starts Pairing and tells the user to approve the prompt on the Monitor with its remote. Success adds the Monitor to the sidebar and to the Quick Panel.
- [ ] When IP Remote is off on the Monitor, Add Monitor says where to turn it on.
- [ ] An address can be typed in, for networks that block discovery.
- [ ] With no paired Monitor, the Quick Panel leads to Add Monitor. A card whose Monitor ended the Pairing leads to pairing again.
- [ ] Covered by automated tests against the fake Monitor.
- [ ] Verified by hand. Pairing with a real Monitor replaces the Pairing in use, so that step is done when the user says so.

## Notes

On macOS a window opened by an app with no Dock icon can open behind the front app; Apple describes this as intended. The second criterion exists to find out early whether it can be worked around.

## Comments
