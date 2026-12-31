---
kind: fixed
---
In Claude Code, a session's events that still wait when its agent closes the Yard Log are recorded before it closes.

A closed Yard Log keeps no event, so the ones that arrived after the close counted nowhere. A call
that closes a Yard Log, drops or ships its Assembly, or records its merge now waits until they are
posted, for at most 5 seconds. A notice in the session gives the number of any left out, and why.
