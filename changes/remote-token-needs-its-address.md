---
kind: security
---
`LOFT_REMOTE_TOKEN` goes only to an address that the environment names too.

Without `LOFT_REMOTE_ENDPOINT` the token is refused, with exit 1, before any connection; until
now it went to the manifest's `remote`, which the repository chooses. A run in CI or by hand that
sets the token alone now sets the address beside it.
