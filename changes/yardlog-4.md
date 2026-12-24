---
kind: changed
---
Yard Log is written in `yardlog/4`, which records the cycle each version of an Assembly's task was written in.

A new cycle of Build writes each task left to do again, as it stands, recording that cycle and the
version it repeats, and so does settling a merge. A change made in another copy stands over the
repeat. An open Yard Log of `yardlog/3` is brought up to `yardlog/4` by its next write. The read,
`loft-yard-write/4` and `loft-yard-wait/3` give each task version's cycle. An older `loft` refuses
to write the new format and names the `loft` it needs.
