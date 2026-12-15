---
kind: security
---
`loft` reads at most 64 MiB of a remote's answer, down from 256 MiB, and at most 1 MiB of each
answer during a sign-in.

A longer answer is refused with exit 1, naming the address and the limit.
