---
kind: fixed
---
`loft yard usage` now waits for the lock when another Yard instance or a different Loft version answers on a stopped older page server's port.

If the wait times out and the registration still names an older version, the command explains how to restart that server if it is still running.
