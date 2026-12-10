---
kind: added
---
A CI job can publish a connected document with a system client's token, as
`docs/publishing.md` now says.

The job gets a token at the server's token endpoint with the client credentials grant, and
`loft publish` runs with it in `LOFT_REMOTE_TOKEN` and the document's address in
`LOFT_REMOTE_ENDPOINT`. A document that holds a copy of another document's Interface cannot
publish this way yet. `loft` itself does not change.
