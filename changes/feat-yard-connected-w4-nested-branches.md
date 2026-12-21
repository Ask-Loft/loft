---
kind: added
---
A wave's Yard Log names its parent's branch and stage: `loft yard write --parent <branch>:<stage>` opens it, with the parent's branch as its base.

The parent's Yard Log is found in the worktree on its branch, else under the writing worktree's
`.yard/`. A parent not found, unreadable, closed (even by a merge) or naming no stage is refused, as is a write
in the wave that adds the parent's stage. Claude Code's `yard_write` takes `parent`. The `yard`
skill has the agent that cuts a wave open its Yard Log at once, and keeps the parent's stage
`planned` until the merging agent writes it `done`.
