---
kind: fixed
---
`loft yard published` now records a publish on the local branch a recorded remote base branch names, such as `develop` for `origin/develop`.

That branch must track the recorded branch, or track none where git knows the remote; a branch of
another name, such as a feature branch created from `origin/develop`, is still refused. A branch
stacked on another feature branch, both merged into `develop`, takes its publish on `develop`: the
command follows the base branch that each Yard Log in the tree records. A refusal names the branch
run on, its upstream and the base branches followed.
