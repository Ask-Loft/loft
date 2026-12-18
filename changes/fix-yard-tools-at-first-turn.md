---
kind: fixed
---
Claude Code Desktop sessions get Yard's tools again: where the session's start missed the mod, the main agent's first turn turns Yard Client on (#48).

Claude Code offers tools registered as a turn starts from that turn's second request on, so such a
session's first request still goes without them. While Yard Client is off, the main agent's turn
checks `loft` once for each session and project directory, which `/cd` moves and a shell `cd` does
not. The session that `/clear` starts checks again, and with a `loft` the mod cannot use, tells the
person again why Yard Client is off.
