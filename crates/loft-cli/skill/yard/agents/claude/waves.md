## A wave's parent in Claude Code

Open a wave's Yard Log with `yard_write`, its `parent` as `BRANCH:STAGE`, its `tree` set to the
wave's worktree and its `branch` to the wave's branch; its `batch` may be empty.

## The wave's review in Claude Code

A wave's review is `/simplify`, then `/code-review`, each run with the Skill tool: `/simplify`
applies its cleanups, and `/code-review` reports the findings you then fix or put to the person.
