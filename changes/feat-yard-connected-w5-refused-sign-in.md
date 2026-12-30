---
kind: added
---
Claude Code tells you when Yard Log no longer reaches Yard Server because your sign-in was refused, and how to sign in again.

With your next prompt, the agent hears it once in a session; what was written waits on this machine
until you sign in with `loft remote login`. The sending also refreshes a sign-in once half of its
access token's lifetime has passed, so that one you use every day does not end overnight:
`loft/remotes.json` keeps that lifetime as `expiresIn`.
