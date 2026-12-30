---
kind: fixed
---
A branch cut from another and merged first, with a merge commit, no longer closes the other's Yard
Log or ships its Assembly while that one holds more work.

Such a branch carries the other's Yard Log into the base branch. Yard Client now takes that Yard Log
as merged only once its own branch is merged too, by a merge commit, a squash or a rebase, and an
Assembly records that merge and its time. A squash that changes nothing in Yard Log leaves no trace
to tell it by: close that Yard Log by hand.
