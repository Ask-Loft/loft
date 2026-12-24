---
kind: changed
---
Yard Log is written in `yardlog/4`, which holds an Assembly, and `loft yard read` prints `loft-yard-read/6`.

An open Yard Log of an older format is brought up to `yardlog/4` by its next write, and a plain one
stays plain. The read gives an Assembly's section, each stage's station and the fields
an Assembly adds to the blocks, which `loft-yard-wait/2` and `loft-yard-write/4` list too. An older
`loft` refuses to write the new format and names the `loft` it needs.
