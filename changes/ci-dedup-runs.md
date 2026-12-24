---
kind: changed
---
CI runs once, not twice, for each push to a contributor's branch with an open pull request into `develop`, `main` or a minor line.

It also runs on each push to `main`, `develop` and the minor lines `develop-X.Y`, and for every
tag. For a branch without a pull request, or one in conflict with its base, start it by hand with
`gh workflow run ci.yml --ref <branch>`, with `-R <owner>/<fork>` for a branch in a fork, after
merging `develop` into a branch cut before this change.
