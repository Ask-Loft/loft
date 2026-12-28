---
kind: added
---
Connected mode sends each version an agent writes to Yard Log on to Yard Server, with the new `loft yard flush`, `loft yard backfill` and `loft yard status`.

Sign in with `loft remote login` and set `git config loft.yardServer true`: each version waits in
an outbox and goes in the background in Claude Code and Codex, the account's name in home
directories' paths written as `user`. `loft yard backfill` queues what was written before or
refused, and `loft yard status` says what waits and why. One that does not go holds up no other.
For continuous integration, `LOFT_YARD_SERVER_ENDPOINT` and `LOFT_YARD_SERVER_TOKEN` do the same.
The yard protocol is 7.
