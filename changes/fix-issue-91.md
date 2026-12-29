---
kind: fixed
---
`loft reconcile` and Yard's trace view no longer run out of stack on Windows on a test file whose syntax nests deeply (#91).

The test locator walked a file's syntax tree one stack frame per level, and the 1 MiB stack that
Windows gives the main thread ran out first. It now walks the tree without recursion, so a
deeply nested file reads the same on every platform.
