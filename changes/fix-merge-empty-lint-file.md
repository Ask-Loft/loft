---
kind: fixed
---
`loft pull` merges a `spec/lint.yaml` that both sides added, one of them empty, as the merge driver does: the file with rules is kept.

It was refused as changed on both sides, while a `git merge` of the same versions gave the file with
rules. `loftspec::change::merge::merge_tree` and `merge_file` now give one answer for it, and for a copy of
another document's Interface that one of two adding sides left empty.
