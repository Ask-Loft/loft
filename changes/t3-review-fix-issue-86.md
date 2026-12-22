---
kind: fixed
---
`loft check` no longer runs `LQ-001` to `LQ-004`, `LQ-007`, `LQ-010` and `V2-007` where they are off.

`LQ-004` and `LQ-007` are off by default, so every check of a tree that leaves them off does less
work. No finding changes.
