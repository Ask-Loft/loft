---
kind: changed
---
CI runs only for pull requests into `main`, `develop` or a minor line, so a pull request stacked on a feature branch gets no run.

Its change is checked once it reaches a pull request into one of those branches. When GitHub moves
a stacked pull request onto `develop` after the one below it merges, close and reopen it, or push
to it, to start its run; `gh workflow run ci.yml --ref <branch>` still runs CI on any branch.
