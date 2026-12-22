---
kind: fixed
---
A Grok Build Terminal UI session whose worktree was removed or renamed is settled as its turn or the session ends.

The hook refused such an end, which left the turn open on the Yard page and the session's tasks active. It
now closes the turn where the session worked, posts what waited, and returns the tasks to open in each
worktree the session wrote Yard Log in that is still there.
