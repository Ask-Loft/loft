---
kind: fixed
---
Claude Code Desktop sessions get Yard's tools again: the mod turns Yard Client on at the main agent's first turn where the session's start missed it (#48).

Claude Code Desktop may start Claude Code before it attaches a session, and the mod's session
start then never reaches it, so the agent was briefed to use Yard's tools it did not have. While
Yard Client is off, the main agent's turn now checks `loft` where the mod has not yet checked for
that session and directory, the first turn after `/clear` included. The notice that Yard Client is
off still shows once in a session.
