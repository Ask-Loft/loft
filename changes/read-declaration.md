---
kind: added
---
`loftspec::codec::read_declaration` reads a monitoring declaration on its own, from the bytes of `spec/berth.yaml`.

It gives the event sources, event kinds and monitoring bindings, whose types are in
`loftspec::base::monitoring`, or the error that reading the whole tree gives, and needs no manifest
or other file.
