---
kind: fixed
---
Every archive of a GitHub release holds `LICENSE` and `NOTICE` beside the binary.

`NOTICE` now holds the text of Mermaid's license in place of its path in the repository. The
release checks what each archive holds before it is approved, and then publishes only archives
with the SHA-256 they had when they were packed.
