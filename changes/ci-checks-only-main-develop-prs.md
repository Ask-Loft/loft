---
kind: changed
---
CI runs only for pull requests into `main`, `develop` or a minor line, so a pull request stacked on a feature branch gets no run.

Its change is checked once it reaches a pull request into one of those branches. Once its base is
`develop`, which GitHub sets only when the merged branch below it is deleted, merge `develop` into
its branch and push to start its run; `gh workflow run ci.yml --ref <branch>` still runs CI on any
branch.
