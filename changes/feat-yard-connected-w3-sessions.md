---
kind: added
---
Connected mode also sends each session's activity and token totals to Yard Server, so that it sees each agent's mode and the tokens each session took.

Each write of Yard Log that saves a session's activity file or totals file puts a version of the
file into the outbox beside the versions of blocks, as a record of its own kind in the same batch,
`record: session`. A session's events and its consultation file stay on the machine.
