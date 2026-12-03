---
kind: added
---
`loftspec::codec::read_copy` reads one copy of another document's Interface on its own, from
its handle, its Interface's slug and the bytes of its file.

It gives the copy that reading the whole tree gives, or the same error, and needs no manifest
or other file, so a tool that keeps copies apart from their tree can read them back.
