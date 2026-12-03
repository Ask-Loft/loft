---
kind: added
---
`loft check` warns of a decimal byte unit, such as `MB`, in a document that also uses binary
units and never defines its decimal ones (`V2-014`).

A reader cannot tell whether `1 MB` is 1,000,000 or 1,048,576 bytes. Settle it with a
definition such as `1 MB = 1,000,000 bytes`, or with a term of `spec/terms.yaml` named after the
unit. `loft check --format json` follows `loft-check/3`, whose rules add `V2-012`, `V2-013` and
`V2-014`.
