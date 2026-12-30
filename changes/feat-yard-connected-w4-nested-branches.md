---
kind: added
---
A wave's Yard Log names its parent's branch and stage: `loft yard write --parent <branch>:<stage>` opens it, with the parent's branch as its base.

A later write can name the parent too, where the base branch recorded is the parent's. The
parent's Yard Log is found in the worktree on its branch, else under the writing worktree's
`.yard/`. A parent not found, unreadable, closed (even by a merge) or naming no stage is refused,
as is a wave's write that adds the parent's stage. Claude Code's `yard_write` takes `parent`, and
the `yard` skill says who opens a wave's Yard Log and ends its stage.
