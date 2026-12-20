---
kind: fixed
---
Yard keeps the main Codex agent's tasks active when an interruption could belong to a subagent.

For hooks that name no agent, Yard checks for running subagents both when it reads the
call and when it records the result. If either check finds one, Yard leaves the tool
call and any guard decision off the main agent's record.
