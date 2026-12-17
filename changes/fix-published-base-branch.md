---
kind: fixed
---
`loft yard published` now records a publish on the local branch a recorded remote base branch names, such as `develop` for `origin/develop`.

git must know the remote, and the branch must track the recorded branch or none; a branch of
another name, such as a feature branch created from `origin/develop`, is still refused. A branch
stacked on another feature branch, both merged into `develop`, takes its publish on `develop`: the
command follows the base branch that each Yard Log in the tree records, a renamed branch's
included. A refusal names the branch run on, its upstream and the base branches followed.
