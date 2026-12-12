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
- [x] Covered by automated tests against the fake Monitor.
- [ ] Verified by hand. Pairing with a real Monitor replaces the Pairing in use, so that step is done when the user says so.

## Notes

On macOS a window opened by an app with no Dock icon can open behind the front app; Apple describes this as intended. The second criterion exists to find out early whether it can be worked around.

## Comments

**Implemented on `feature/SYK-07`. Nobody has pressed anything in the app yet.** The session that wrote it cannot click a menu bar icon, so every criterion about what the Deck looks like or does when pressed stays open until the user has tried it. The one ticked is the one the tests prove.

The second criterion, measured and still open: with a timer standing in for the menu, `Open Deck` was run in a build of the app while another app was in front, and again after a third app had been brought in front of the open Deck. Both times macOS reported SammyDeck as the front app and the Deck as the front window, with no Dock icon. Showing the window and then asking for the focus is all it took. What was not tried: the menu itself, and a front app that is full screen.

What stands behind the rest:

- What the Deck lists and how a Pairing ends is `Deck` in `crates/core`, tested against the fake Monitor (`crates/core/tests/deck.rs`, 8 tests): the Monitors found, with the paired one and the TV marked; a Pairing that is approved, not approved, met by IP Remote being off, by nothing answering, or by something that is not a Samsung monitor; something typed that is not an address; forgetting.
- That an open Quick Panel gains a card when a Monitor is paired through another store, and loses it when it is forgotten, is tested in `crates/core/tests/quick_panel.rs`. It passed as written: the panel already read the Pairings anew each time it asked.
- The interface was looked at in headless Chrome through `/preview.html?window=deck`: a Monitor's page, the question before forgetting, Add Monitor with a paired Monitor, an unpaired one and a TV, the line that says to approve the prompt, IP Remote off, not approved, no paired Monitor; and the Quick Panel's two ways into Add Monitor. English and Turkish.

Decisions worth knowing about:

- IP Remote being off is told apart from a Monitor that is not there by what answers: the Monitor says who it is on one port and nothing answers on the IP Control port. `Error::IpRemoteOff` is new, `sammy pair` reports it too, and the fake Monitor has `ip_remote: false` to behave that way. That a real Monitor with IP Remote off behaves this way is an assumption: it was not measured, since no real Monitor answered the search on the day this was written. A Monitor that closes only that port for another reason would be told the same thing.
- The path to IP Remote is shown in the Monitor's own English menu words, in both languages, since that is what is on its screen. Both known places are given, as in the README.
- A typed address is a host and nothing else, on the standard ports. A URL or a host with a port is refused before anything is asked of the network.
- A paired Monitor can be paired again from Add Monitor (`Pair Again`), which replaces the Pairing. That is what a card whose Monitor ended the Pairing leads to: it opens Add Monitor, where the Monitor is listed.
- Somebody has 90 seconds to approve the prompt, as with `sammy pair`. The Deck cannot take the request back in that time; the other buttons wait for it.
- Closing the Deck hides it. The Deck reads the paired Monitors when it is opened and when its window gets the focus, so a `sammy pair` made meanwhile shows up.
- The Deck and the Quick Panel each have a store of their own on the same files.
- `sammy pair` is no longer named in the Quick Panel, and `Command.tsx`, which drew it, is gone.

Not verified: everything in the app itself (the menu, the window, each button, Turkish), a real Monitor, and Windows. Pairing with a real Monitor replaces the Pairing in use, so it waits for the user's word.
