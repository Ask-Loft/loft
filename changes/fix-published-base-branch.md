---
kind: fixed
---
`loft yard published` now records a publish on a branch that tracks the base branch Yard Log records, such as `develop` for `origin/develop`.

Where the branch it runs on tracks no branch, a base branch that names it on a remote git knows
counts too. A branch stacked on another feature branch, both merged into `develop`, takes its
publish on `develop`: the command follows the base branch that each Yard Log in the tree records.
A refusal now says which branch it ran on, the branch that one tracks, and the base branches it
followed.
