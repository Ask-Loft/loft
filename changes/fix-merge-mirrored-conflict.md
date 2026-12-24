---
kind: fixed
---
A merge now writes one conflict when the same two values appear with `ours` and `theirs` swapped.

If the merge finds the conflict again, its side names follow the current merge.
Otherwise the first copy from ours keeps its side names, or the first from theirs if ours has none.
