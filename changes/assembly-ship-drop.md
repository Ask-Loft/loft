---
kind: added
---
An Assembly ships through its pull request, recorded with `loft yard assembly pr`, and is dropped with `loft yard close --drop` and the person's reason.

A merged pull request, or a base branch that holds the Assembly's Yard Log, ships it. A drop is
final, and `loft yard assembly check --base <revision>` fails in CI while a change brings a dropped
Assembly in. `loft yard close --format json` follows `loft-yard-close/2`, which adds the outcome
`dropped`. In Claude Code, `yard_close` takes `drop` and `yard_assembly` takes `pr`.
