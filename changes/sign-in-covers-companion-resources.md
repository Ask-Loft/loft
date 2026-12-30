---
kind: added
---
One sign-in, with one consent, can cover every companion resource that a remote lists beside
the document.

`loft remote set`, `loft remote login` and the sign-ins of `loft interface` ask for the
resources named in the remote's `companion_resources`, and leave out with a warning one on another
origin or whose metadata does not match. `loft/remotes.json` keeps them under `issuer` and
`resources`. `loft yard flush` calls the one of the kind `yard`, where connected mode is on. An
earlier `loft` that refreshes such a sign-in keeps the remote's own resource alone.
