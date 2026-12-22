---
kind: changed
---
`loft reconcile` and Yard’s trace view parse test files in parallel when multiple cores are available.

The Linux releases use mimalloc for all commands so that parallel parsers can allocate memory
without waiting for musl’s allocator lock.
