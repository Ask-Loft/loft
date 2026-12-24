---
kind: added
---
A Yard Log task may have the type `review`, so a review at Build of an Assembly is recorded and its tokens counted.

Such a task names no spec node, is marked on the page and does not hold QA back. Tokens that
`loft yard usage` records for a task already done now count toward that task too, and a task written
again without its type keeps it. The type comes with `yardlog/4`: an older `loft` reads such a Yard
Log without its reviews and never writes it. `loft yard write` follows `loft-yard-write/4`.
