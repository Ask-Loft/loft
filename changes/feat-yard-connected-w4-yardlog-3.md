---
kind: changed
---
Yard Log's format is now `yardlog/3`, which adds a wave's parent to its root, and `loft yard write` writes `loft-yard-write/3`.

An older `loft` says a newer one is needed instead of writing a `yardlog/3` log. An open
`yardlog/2` log is upgraded at its next change; a closed one stays as it was written.
`loft-yard-write/3` adds the error kind `parent`.
