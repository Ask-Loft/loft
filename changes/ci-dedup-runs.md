---
kind: changed
---
CI checks a contributor's change once, on its pull request, and no longer again on each push to the branch.

It still runs on each push to `main`, `develop` and the minor lines `develop-X.Y`, and for every
tag. For a branch without a pull request, or one in conflict with its base, start it by hand with
`gh workflow run ci.yml --ref <branch>`, after merging `develop` into a branch cut before this
change.
