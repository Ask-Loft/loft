---
kind: changed
---
`loft check --format json` follows `loft-check/4`, whose rules add `V2-012` to `V2-020`.

The place of a finding about `spec/berth.yaml` is a line of that file, and its `term` is the path to
the fault, such as `page_latency.window`. Its `subjects` still give the place of the Quality
Attribute it names, where the document holds one.
