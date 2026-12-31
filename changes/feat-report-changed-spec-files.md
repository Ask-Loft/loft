---
kind: fixed
---
A branch that changes only `spec/berth.yaml` or only `spec/lint.yaml` is no longer told that its specification has not changed.

`loft status --base`, `loft review --base`, the Yard page's `spec-change` and `publish` views, and an
Assembly's specification card and its briefs of Build and QA name each of the two files that was
added, changed or removed. What changed in a file is read in `git diff`, by the command that the
briefs give, and an added file is read whole.
