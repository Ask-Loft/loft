---
kind: added
---
A wave's Yard Log names its parent's branch and stage: `loft yard write --parent <branch>:<stage>` opens it, with the parent's branch as its base.

The parent's Yard Log is found in the worktree on its branch, else under the writing worktree's
`.yard/`. A parent not found, closed or naming no stage is refused, and so is a write in the wave
that adds the parent's stage. Claude Code's `yard_write` takes `parent`. The `yard` skill keeps the
parent's stage for a wave `planned` until the agent that merges the wave writes it `done`.
