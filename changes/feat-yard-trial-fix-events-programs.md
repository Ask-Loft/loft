---
kind: fixed
---
An Assembly's consultation counts no shell word or argument, such as `do`, `[` or `--accept`, as a program that ran.

Words of the shell's grammar, elements of an array, patterns of a `case` and arguments after a
`$(…)` were counted, while the command after a `do` or a `then` was missed. Each command now counts
by its own program. Counts kept before stay as they were.
