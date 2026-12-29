---
kind: fixed
---
An Assembly merged without a recorded pull request no longer keeps its Ship cycle open, and one
whose Yard Log was closed before the merge reads as shipped.

Once the base branch holds its Yard Log, a `loft yard` command or Yard page read in the
Assembly's own worktree, or a publish recorded from the base branch, records the merge as git
gives it, with the `source` `base`, ending the Ship cycle and closing Yard Log. Other worktrees
read the Assembly as shipped. A pull request recorded as merged later takes that merge's place.
Time in which every agent was idle before the merge counts as paused.
