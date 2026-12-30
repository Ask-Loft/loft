---
kind: breaking
---
`loftspec`'s tree merger names every file that the two sides changed apart, in `TreeMergeError::Files`, where `File` named the first alone.

`loft pull` prints them all: `spec/lint.yaml`, `spec/berth.yaml` and each copy of another
document's Interface.

Migration: match `TreeMergeError::Files`, a list of each refused path with its error, in place of
`TreeMergeError::File`.
