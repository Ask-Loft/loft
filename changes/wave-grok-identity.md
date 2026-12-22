---
kind: fixed
---
`loft yard` refuses a Grok Build Agents Window agent that names itself by an id no conversation start gave it.

The client can leave out a conversation's start, and an agent could then use a stage's key as its caller.
Each command now checks that the hook recorded the start of that exact id, and exits 1 if it didn't or once
the conversation has ended; `loft yard wait` stops too, and `loft yard continue` checks `--from`. After
updating, open a new conversation in the Agents Window. `docs/yard.md` says how to get a caller. Other hosts
are taken as before.
