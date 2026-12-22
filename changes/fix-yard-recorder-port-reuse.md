---
kind: fixed
---
`loft yard usage` now waits for the lock when another Yard instance or a different Loft version answers on a stopped older page server's port.

Without an instance ID or a readable token, the command can only compare versions. Another server reporting the same older version can still trigger a restart request. If the wait times out and the registration still names an older version, the command explains how to restart that server if it is still running.
