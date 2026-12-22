---
kind: fixed
---
`loft yard` refuses a Grok Build Agents Window agent that names itself by an id no conversation start gave it.

The client can leave out a conversation's start, and an agent could then use a stage's key as its caller.
Each command now checks that the hook recorded the start, before it reads or changes anything, and exits 1
if it didn't or if the conversation has ended. `docs/yard.md` says how to get a caller. Other hosts are
taken as before.
