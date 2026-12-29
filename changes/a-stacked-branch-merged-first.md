---
kind: fixed
---
A branch cut from another and merged first no longer closes the other's Yard Log or ships its
Assembly.

Such a branch carries the other's Yard Log into the base branch. After a merge commit, Yard Client
now takes that Yard Log as merged only once its own branch is merged too. A squash or a
fast-forward does not tell whose commits came, so it still counts as the merge.
