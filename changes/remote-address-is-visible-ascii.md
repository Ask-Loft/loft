---
kind: security
---
A remote's address must be visible ASCII, with no query, fragment or user information.

The manifest, `LOFT_REMOTE_ENDPOINT`, `loft remote set` and each entry of `documents` are checked
before any request, and the error names the address escaped and without its user information.
`loft remote remove` still disconnects such a document. A sign-in holds its resource, its issuer
and each companion resource to the same rule.
