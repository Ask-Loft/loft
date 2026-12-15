---
kind: added
---
`git config loft.yard request` keeps Yard Client out of a repository's sessions until you ask for it.

A session asks with `/loft:assembly` or `/loft:yard`, or when its agent loads the `assembly` skill;
in Codex, with `$loft:yard`. It then has its briefing, its tools and its page. A session that kept
Yard Log before, and one on a branch whose Assembly is under way, need not ask. `loft yard
protocol` reports the waiting as `workingTree.onRequest`.
