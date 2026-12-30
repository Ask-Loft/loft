---
kind: fixed
---
The `assembly` skill has a main Assembly commit what its sub-assemblies wrote to its Yard Log before it rebases.

The sessions of a main's sub-assemblies write the main's Yard Log in the main's worktree, and those
uncommitted changes stopped the main's rebase onto its base. Where the repository commits `.yard/`,
the skill now has the main commit them first.
