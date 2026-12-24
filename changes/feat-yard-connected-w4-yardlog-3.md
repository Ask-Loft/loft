---
kind: changed
---
Yard Log's format is now `yardlog/4`, which adds a wave's parent to its root, and `loft yard write` writes `loft-yard-write/4`.

Update `loft` and its plugins together, on each machine that works on the branch. An older Claude
Code plugin does not speak this `loft`'s yard protocol and leaves Yard off. An open log of an
older format is upgraded at its next change, and from then on an older `loft` says a newer one is
needed instead of writing it. A closed log stays as it was written. `loft-yard-write/4` adds the
error kind `parent`.
