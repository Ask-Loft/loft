---
kind: fixed
---
Yard keeps the main Codex agent's tasks and usage when an interruption could belong to a subagent.

For hooks that name no agent, Yard checks for running subagents, typed or not, when it reads the
call and when it records the result. If either finds one, the call and any guard decision stay off
the main agent's record. An interruption that names the main agent's current turn still stops its
automatic continuation and closes that turn's usage.
