---
kind: added
---
A Yard Log task may have the type `review`, so a review at Build of an Assembly is recorded and its tokens counted.

Such a task names no spec node, since a review reads the whole change. Tokens that `loft yard usage`
records for a task that is already done now count toward that task, and not only toward its stage. An
older `loft` cannot read a Yard Log that holds such a task. `loft yard write --format json` follows
`loft-yard-write/4`.
