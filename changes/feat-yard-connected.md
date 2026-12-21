---
kind: added
---
Connected mode sends each version an agent writes to Yard Log on to Yard Server, with the new `loft yard flush` and `loft yard status`.

With `LOFT_YARD_SERVER_ENDPOINT` and `LOFT_YARD_SERVER_TOKEN` both set, each version waits in an
outbox, `~/.yard/outbox/`, and a flush sends it in the background as a batch, `yardlog-batch/1`:
the Loft mod in Claude Code and the Codex Yard worker run it, so no command waits for Yard Server.
`loft yard status` says whether versions leave the machine. The yard protocol is 6. Without both
variables, Yard Log stays on the machine.
