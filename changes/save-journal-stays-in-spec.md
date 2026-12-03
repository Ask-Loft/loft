---
kind: security
---
A repository can no longer make `loft` write or delete files outside `spec/` through a save's
journal.

The next command to open a tree checks a committed `.loft/save/plan.json` whole before any file
moves, and refuses, with exit 1, one that names a path other than `spec/`, the lock, the trace or
an importer's sidecar, or one that leads through a link out of `spec/`. A save refuses the same
paths, so a tree whose `spec/` is a link out of its directory is no longer saved.
