# SammyDeck

Desktop control of Samsung smart monitors over the local network. This is the language for the devices, what they can do, and how a computer relates to them.

## Language

### Devices

**Monitor**:
A Samsung smart monitor reached over the local network. It exists for SammyDeck whether or not any computer is currently showing a picture on it.
_Avoid_: Device, TV, screen

**Display**:
A screen as the operating system sees it through a video cable. A Display may be the picture a Monitor is showing, but neither implies the other: a Monitor switched to another input is still a Monitor, and no longer a Display of this computer.
_Avoid_: Screen, monitor (for the operating-system concept)

**Input**:
One of the video connections of a Monitor that it can show a picture from.
_Avoid_: Source, input source, port

**Home Input**:
The Input on which this computer appears on a given Monitor. Each computer has its own Home Input per Monitor.
_Avoid_: Default input, my input, primary input

**Pairing**:
The standing permission to control one Monitor, granted by a person approving a prompt on that Monitor. A Monitor can end a Pairing on its own, and pairing again replaces the Pairing that was there.
_Avoid_: Connection, login, registration

**Off**:
Said of a Monitor that shows no picture but still answers on the network, so it can be turned on from a computer.
_Avoid_: Standby, asleep, sleeping

**Unreachable**:
Said of a paired Monitor that does not answer at all, whatever the reason: unplugged, on another network, or no longer accepting control from the network. It cannot be turned on from a computer.
_Avoid_: Offline, disconnected, down

### Control

**Capability**:
A single thing a particular Monitor can be asked to report or change, such as Brightness, Volume or Game Mode. Which Capabilities exist differs from Monitor to Monitor.
_Avoid_: Feature, setting, method

**Kind**:
What the values of a Capability look like: a **range** (a whole number between two ends, on the Monitor's own scale), a **switch** (on or off) or a **choice** (one of a set of words that the Monitor does not list).
_Avoid_: Type, slider, toggle, dropdown, enum

**Probe**:
Asking a Monitor, without changing anything on it, which Capabilities it has.
_Avoid_: Scan, detect, trial

**Probe report**:
What a Monitor answered when probed, written so that it can be posted in public: the model code and the shape of each answer, with no value the Monitor answered with. It lists IP Control methods, not Capabilities, because it is for finding Capabilities SammyDeck does not know yet.
_Avoid_: Diagnostics, dump, telemetry

**Unavailable**:
Said of a Capability a Monitor has but will not report or change right now, for instance because of the picture mode it is in. Not the same as a Capability the Monitor does not have.
_Avoid_: Unsupported, disabled, missing

**Brightness**:
The light output of a Monitor's panel, on the Monitor's own scale of 0 to 50. It is the setting the Monitor's on-screen menu calls Brightness.
_Avoid_: Backlight, luminance

### App surfaces

**Quick Panel**:
The small panel that opens from the menu bar or system tray icon, holding the controls used every day.
_Avoid_: Popover, tray menu, widget

**Deck**:
The full window that shows every Capability of every Monitor.
_Avoid_: Settings window, dashboard, main window

**Settings**:
The page of the Deck for what is about SammyDeck itself and not about a Monitor, such as its language. What a Monitor can report or change is a Capability, never a setting.
_Avoid_: Preferences, options

**Launch at login**:
SammyDeck starting by itself, without a window, when its user logs in to the computer.
_Avoid_: Autostart, startup item, run at boot
