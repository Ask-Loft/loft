---
kind: changed
---
Yard Log is written in `yardlog/4`, which records the cycle each version of an Assembly's task was written in.

When a cycle starts at Build, each task of Build left to do is written again as it stands, its new
version recording that cycle. An open Yard Log of `yardlog/3` is brought up to `yardlog/4` by its
next write. The read gives each task version's cycle, which `loft-yard-write/4` and
`loft-yard-wait/3` list too. An older `loft` refuses to write the new format and names the `loft`
it needs.
