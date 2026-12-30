---
kind: added
---
A `loft yard` command given `--branch <name>` is refused where its worktree is on another branch, so that no write lands in another branch's Yard Log.

Each command that acts on a branch's Yard Log takes it beside `--tree`, or alone, but `loft yard
published`, whose `--branch` names the branch merged. In Claude Code each of Yard's tools takes an
optional `branch`, and the `yard` skill says to name it beside the tree.
