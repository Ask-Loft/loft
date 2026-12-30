---
kind: fixed
---
A Yard Log on a branch that takes an earlier branch's name no longer reads as closed by that
branch's merge.

Yard Client tells the Yard Log on the base branch by its key, not by its path alone, so an Assembly
there is neither shipped nor its drop checked by another's merge. A merge that was reverted and made
again is recorded as the later one. An Assembly's cycle also ends where `log.showSignature` or
`log.showRoot` changes what git's log prints.
