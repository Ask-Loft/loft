---
kind: changed
---
Yard Log's format is now `yardlog/4`, which adds a wave's parent to its root, and `loft yard write` writes `loft-yard-write/4`.

An older `loft` says a newer one is needed instead of writing a `yardlog/4` log. An open log of
an older format is upgraded at its next change; a closed one stays as it was written.
`loft-yard-write/4` adds the error kind `parent`.
