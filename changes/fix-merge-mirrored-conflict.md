---
kind: fixed
---
A merge now writes one conflict when the same two values appear with `ours` and `theirs` swapped.

If the merge finds the conflict again, its side names follow the current merge.
Otherwise the merge keeps a swap made on either branch to a conflict already in the base.
For a conflict added since the base, the first copy from ours takes precedence.
