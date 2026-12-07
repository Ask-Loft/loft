---
kind: added
---
`docs/publishing.md` says how a CI job publishes a connected document with no person at it to
sign in.

A system client, registered for the document on the server, gets a token at the server's token
endpoint with the client credentials grant, and `loft publish` runs with that token in
`LOFT_REMOTE_TOKEN` and the document's address in `LOFT_REMOTE_ENDPOINT`. Nothing in `loft`
changes.
