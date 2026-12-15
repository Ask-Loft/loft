---
kind: added
---
`loft pull` reads a public document without a sign-in.

Where no sign-in is kept for the address and `LOFT_REMOTE_TOKEN` is unset, it asks without a
token, and where the remote then answers `401`, the error gives the remote's status and code.
`loft publish` still needs a sign-in.
