---
kind: fixed
---
The `assembly` skill says in what order a main starts its sub-assemblies, and with what prompt.

A sub-assembly whose part builds on another's has its branch cut from the base only once the
fetched base holds that one's merge. The skill gives the prompt that starts each sub-assembly's
session, and has Claude Code start it with a tool that starts a session in another worktree, such
as a thread of T3 Code, or else give the person the worktree and the prompt.
