---
kind: changed
---
`loft status --format json` follows `loft-status/4`, whose `base` gains `files`: each of `spec/lint.yaml` and `spec/berth.yaml` that differs from the base.

Each entry holds the file's path and its change: `added`, `changed` or `removed`. The list is empty
where neither file differs.
