---
kind: changed
---
Yard Log is written in `yardlog/4`, which records the cycle each version of an Assembly's task was written in.

A new cycle of Build writes each of its tasks left to do again, as it stands, recording that
cycle, and so does settling a merge. An open Yard Log of `yardlog/3` is brought up to `yardlog/4`
by its next write. The read gives each task version's cycle, as `loft-yard-write/4` and
`loft-yard-wait/3` do. A `cycle` where none belongs is refused on read. An older `loft` refuses to
write the new format and names the `loft` it needs.
