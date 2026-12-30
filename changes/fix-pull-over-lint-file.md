---
kind: fixed
---
`loft pull --sequence` and `loft pull --branch` refuse to overwrite a `spec/lint.yaml` that was added or changed since the last publish.

It was lost where `loft.lock.json` names no `stateView`, as after a publish without the file or by
an older `loft`. Such a pull now asks the remote for the published state, one more request, and
compares the file with it. A file as it was published is pulled over as before. Where the remote
does not hold that state, the pull is refused and says how to go on. A file deleted since goes
unnoticed, and may come back.
