# Capabilities are probed, valid values are learned

SammyDeck keeps no table of what each monitor model supports. When it meets a Monitor it asks, read-only, which Capabilities answer, and remembers the result. The Monitor tells "no such method" apart from every other outcome, so this is reliable, and it means an untested model works with whatever it happens to support instead of waiting for someone to add it to a list.

The Monitor will not say which values a choice accepts (which Inputs exist, which picture modes), so those are assembled from three places: candidates shipped with the app, values the Monitor reports on its own over time, and a detection run that tries candidates and restores the starting value.

## Consequences

SammyDeck never writes a trial value on its own initiative. Detection changes what is on screen, so it only runs when the user starts it.
