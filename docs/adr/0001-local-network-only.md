# Local network only: no cloud, no account

SammyDeck talks to Monitors exclusively over the local network and never through Samsung's SmartThings cloud. SmartThings would hand us things the local protocols hide (the list of valid inputs and picture modes, the firmware version), but it needs a Samsung account and an internet connection, is reported to return stale or incomplete data for monitors, and Samsung has announced that API access stops being free in December 2026, with a paid plan that is not sold in every country. A public, free tool cannot depend on that.

The same rule covers the app itself: no telemetry and no crash reporting. The single outbound connection is a check for new releases on GitHub, which the user can switch off.

## Consequences

Anything the local protocols do not expose has to be discovered locally or left out.
