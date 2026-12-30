---
kind: fixed
---
`loft pull --sequence` and `loft pull --branch` refuse to overwrite a `spec/lint.yaml` that was added or changed since the last publish.

It was lost where `loft.lock.json` names no `stateView`, as after a publish without the file or by
an older `loft`. Such a pull now asks the remote for the published state and compares the file with
it, which costs one more request. A tree that holds the file as it was published is pulled over as
before. Where the remote does not hold that state, the pull is refused, and the refusal says how to
pull all the same.
