---
kind: fixed
---
An Assembly merged without a recorded pull request no longer keeps its Ship cycle open, and one
whose Yard Log was closed before the merge reads as shipped.

Once the Assembly's own branch is merged, even if squashed, rebased by the forge or amended since,
the next read in its worktree records the merge as git gives it, ends the Ship cycle and closes Yard
Log; others read it as shipped. A branch cut from it and merged first does not ship it. A pull
request recorded as merged later takes that merge's place, and time in which every agent was idle
before the merge counts as paused.
