---
kind: added
---
Connected mode also sends each session's activity and token totals to Yard Server, so that it sees each agent's mode and the tokens each session took.

Each write of Yard Log that saves a session's activity file or totals file, and each totals file
`loft yard upgrade` rewrites, puts a version of the file into the outbox as a record of its own
kind, `record: session`; a version still waiting gives way to the next one of its file. A version
too large for a batch of its own stays out with a warning. A session's events and its consultation
file stay on the machine.
