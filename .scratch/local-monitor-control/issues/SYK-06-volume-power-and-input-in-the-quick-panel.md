# SYK-06: Volume, power and Input in the Quick Panel

Status: ready-for-agent
Blocked by: SYK-05

## What to build

The rest of a Monitor's card: volume with mute, the Input it is showing, and power. With power comes what a card looks like when its Monitor is Off, when it is Unreachable, and when the Monitor has ended the Pairing.

## Acceptance criteria

- [ ] The card has a volume slider that behaves as the Brightness slider does, and a mute button.
- [ ] The card shows the Monitor's Input. It is a label while only one Input is known for that Monitor, and a choice among the known ones once the Monitor has reported more than one.
- [ ] The card has a power button, set apart from the sliders. It turns the Monitor off without asking for confirmation.
- [ ] The card of a Monitor that is Off shows only its name, that it is Off, and a button that turns it on. Turning on uses IP Control. The card shows its controls again once the Monitor reports that it is on.
- [ ] The card of a Monitor that is Unreachable says so and names the likely reasons (unplugged, on another network, IP Remote switched off). It has nothing to press.
- [ ] The card of a Monitor that has ended the Pairing says so and says how to pair again.
- [ ] A Capability the Monitor does not have has no control on the card. One that is Unavailable is shown greyed.
- [x] The fake Monitor can be Off the way the S9 is (answering, reporting its power as Off) and can be stopped, so all three states are covered by automated tests.
- [ ] Verified by hand against a real Monitor: volume, mute, off, on.

## Notes

What a ViewFinity S9 did when tried by hand with `sammy` on 2026-12-12:

- Volume and mute are written and read back. Muting does not change the volume.
- Turned off, the S9 keeps answering IP Control. It reports its power as Off, its Brightness can still be read, and reading every ten seconds for a hundred seconds did not turn it on. Device info on port 8001 reports `PowerState` as `standby`.
- `powerOn` over IP Control turned it on in under seven seconds.
- Writing the Input it was already on was accepted. Eleven guessed names for its other Input were refused. This is why Input is only shown until the Monitor has reported another one.

Not known: whether a Monitor that has been Off for hours still answers. If it does not, it will look Unreachable; that is the case Wake-on-LAN would be for, and it is not part of this issue.

## Comments

**Implemented on `feature/SYK-06`. Nobody has seen it in the app yet.** The session that wrote it cannot click a menu bar icon, so every criterion that is about what the card looks like or does when pressed stays open until the user has tried it. The one ticked is the one the tests prove.

What stands behind each criterion as of now:

- What a card holds in each state, and every change that can be made from it, is `QuickPanel` in `crates/core`, tested against the fake Monitor (`crates/core/tests/quick_panel.rs`, 23 tests): on with its controls, Off, Unreachable, a Pairing the Monitor ended, Capabilities the Monitor does not have, ones that are Unavailable, volume, mute, off, on (from the card, and from elsewhere while the panel is open), an Input that can be chosen once the Monitor has reported another, and an Input the Monitor refuses.
- The interface was looked at in headless Chrome through `/preview.html` in each of those states, including a card with everything Unavailable and one with Mute and no volume. Nothing was pressed there.

Decisions worth knowing about:

- A card is in one of six states: being asked, on, Off, Unreachable, Pairing ended, or could not be asked for another reason, which shows the reason as it is (a credential store that refuses, for one).
- Power is asked first. A Monitor that says Off is asked nothing else. A Monitor without Power is taken to be on and has no power button; one whose Power is Unavailable is taken to be on and has it greyed.
- Mute, power and Input answer with the whole card, asked for again after the change, since one change can bring others: a Monitor that was turned on has its controls back. A Monitor that goes on saying Off for a moment after being turned on keeps its Off card until the open panel next asks it.
- The Inputs to choose from are the ones the Monitor has itself reported, not the ones SammyDeck ships with: a name that was never seen on this Monitor may be one it refuses. Whether there is a choice at all is decided in `QuickPanel`, not in the interface.
- An Unavailable control is greyed and has a dash for a value. Unavailable Mute or Power greys the button. Mute sits with the volume slider, and on a row of its own on a Monitor that has no volume.
- A reading that was asked for before a change made from the panel is dropped whole, not merged; the open panel asks again soon after.
- That a change was not taken is said on the card until the card is next told what to show.
- The fake Monitor already could be Off (it reports what it was last told) and stops when dropped. What it gained is `refuse`, to make a method it has Unavailable.
- An open panel now asks each Monitor five things, one after the other, and again three seconds after the slowest Monitor has answered or failed to. An Unreachable Monitor takes several seconds to fail, so with one among them every card is that much less fresh.

Found in review and fixed: Mute vanished with a missing or Unavailable volume; a "did not take that" line stayed on the card for good; Unavailable Power was a live button; a learned-values file that could not be read took the whole card with it; two tests passed with the behaviour they name broken.

Known and left: a Monitor whose access token is gone from the credential store shows the error's own English text and no hint to pair again, which is what would fix it.

Not verified: everything in the app itself (the look of the card, the buttons, the Input choice, Turkish), and a real Monitor: volume, mute, off, on. Still open from SYK-05, on the same window: that Esc and a click outside close the panel, and that it opens over a full-screen app.
