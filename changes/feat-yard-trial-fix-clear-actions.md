---
kind: fixed
---
The Loft mod offers in `yard_assembly` only the actions the `loft` it runs has, and says when `loft` refuses a call's usage.

`loft yard protocol` lists the actions of `loft yard assembly` in `assemblyActions`, under the
schema `loft-yard-protocol/6`. The mod's `yard_assembly` offers those it knows, or those of the
reported protocol for a `loft` that lists none, and refuses another, naming `action`. A `loft yard`
command that exits 2 gives what `loft` printed on standard error, and says to bring `loft` up to
date where it lacks a subcommand or an argument.
