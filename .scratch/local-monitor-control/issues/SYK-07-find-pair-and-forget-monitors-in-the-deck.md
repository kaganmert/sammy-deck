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

- What the Deck lists and how an attempt at a Pairing ends is `Deck` in `crates/core`, tested against the fake Monitor (`crates/core/tests/deck.rs`, 12 tests): the Monitors found, with the paired one and the TV marked; an attempt that is approved, not approved, met by IP Remote being off, by nothing answering, by a connection lost while the prompt is up, or by something that is not a Samsung monitor; something typed that is not an address, and a typed name that leads nowhere; pairing again with a Monitor that ended the Pairing; forgetting.
- That an open Quick Panel gains a card when a Monitor is paired through another store, and loses it when it is forgotten, is tested in `crates/core/tests/quick_panel.rs`. It passed as written: the panel already read the Pairings anew each time it asked.
- The interface was looked at in headless Chrome through `/preview.html?window=deck`: a Monitor's page, the question before forgetting, Add Monitor with a paired Monitor, an unpaired one and a TV, the line that says to approve the prompt, a Pairing that was made, IP Remote off, not approved, no paired Monitor; and the Quick Panel's two ways into Add Monitor. English and Turkish.

Decisions worth knowing about:

- IP Remote being off is told apart from a Monitor that is not there by what answers: the Monitor says who it is on one port and no connection can be made to the IP Control port. A connection that is made and then lost is reported as no answer. `Error::IpRemoteOff` is new, `sammy pair` reports it too, and the fake Monitor has `ip_remote: false` to behave that way. That a real Monitor with IP Remote off behaves this way is an assumption: it was not measured, since no real Monitor answered the search on the day this was written. A Monitor that closes only that port for another reason would be told the same thing.
- The path to IP Remote is shown in the Monitor's own English menu words, in both languages, since that is what is on its screen. Both known places are given, as in the README.
- A typed address is a host and nothing else, on the standard ports. A URL or a host with a port is refused before anything is asked of the network.
- A paired Monitor can be paired again (`Pair Again`), from its own page and from Add Monitor. A card whose Monitor ended the Pairing opens the Deck at that Monitor's page, where `Pair Again` asks the Monitor at the address it was last reached at, so it works on a network that blocks the search too. Nothing is asked first: the prompt on the Monitor is the question, and the Pairing in use is only replaced once somebody approves it there.
- Somebody has 90 seconds to approve the prompt, as with `sammy pair`. The Deck cannot take the request back in that time. There is one attempt at a time for the whole Deck: the line that says to approve the prompt, and then how it ended, stay at the top of whichever page is shown, also after the window was closed and opened again, and every button that pairs or forgets waits.
- The Deck's window exists from the start, hidden. It searches the network only once it has been opened.
- Closing the Deck hides it. The Deck reads the paired Monitors when it is opened and when its window gets the focus, so a `sammy pair` made meanwhile shows up.
- The Deck and the Quick Panel each have a store of their own on the same files.
- `sammy pair` is no longer named in the Quick Panel, and `Command.tsx`, which drew it, is gone.

Found in review and fixed: a waiting Pairing vanished from the Deck, and a second one could be started, when the page was changed or the Deck opened again; the hidden Deck searched the network at every launch; any lost connection during Pairing was reported as IP Remote being off; a forget that failed left the sidebar as it was; a search that failed read as one that found nothing; a card whose Monitor ended the Pairing led to a list the Monitor might not be on; the fake Monitor gave its IP Control port up when IP Remote was off, where another test could have taken it; a test could hang instead of failing; the outcome of an attempt was named `Pairing`, which the glossary keeps for the standing permission (now `PairingAttempt`).

Found when the user tried the Quick Panel on three Displays, and fixed here although it is SYK-05's window:

- The panel could not be closed at all: not by a click elsewhere, not by a second click on the icon. Showing it called the panel's `to_window` to give the interface the keys, and that turns the panel back into an ordinary window and takes it out of the list of panels, so nothing found it to hide it afterwards. It had been that way since the Esc fix in SYK-05. Measured after the fix, with a timer standing in for the clicks: open, a second toggle closes it, open again, another app coming to the front closes it.
- The panel opened in the corner of another Display than the icon's. `monitor_from_point` answered with the wrong Display for a point on the first one; the Display is now found from the areas the Displays report (`display_of`, tested), and the panel is placed in logical pixels. Measured: under the icon, on its Display.

Still not verified there: Esc, a click on another app's window while that app is already in front, and an icon clicked on the second or third Display.

Known and left: the menu has Open Deck and Quit, as this issue asks, and not yet the Check for Updates the spec lists. A typed address is IPv4 or a name; IPv6 is not taken. A connection that cannot be made for another reason than IP Remote (a TLS failure before any answer) is still reported as IP Remote being off. On macOS the fake Monitor with IP Remote off leaves a connection unanswered where Linux refuses it, so those two tests take the three seconds of the connect timeout there. Nothing tests an approval that never comes: the fake Monitor declines at once.

Not verified: everything in the app itself (the menu, the window, each button, Turkish), a real Monitor, and Windows. Pairing with a real Monitor replaces the Pairing in use, so it waits for the user's word.
