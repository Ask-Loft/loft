---
kind: breaking
---
A tab after a field's colon or an entry's dash is an error in each YAML file `loft` keeps, also after a space, where it was taken for a part of the value.

This version reads no commit and no published state that holds such a tab, so `--base`,
`--baseline`, `loft pull` and `loft remote set` refuse one. The likeliest place is `spec/lint.yaml`,
which `loft fmt` never rewrites.

Migration: before you upgrade, delete each such tab, or put its value in double quotes, and publish.
With the version you still have, run `loft pull` in each clone of a connected document, so that no
lock names a publish that holds one, and run `loft remote set` for a document you mean to connect
whose history holds one.
