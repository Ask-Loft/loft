---
kind: added
---
An Assembly's spec diff is measured once it is written, and flagged where its size calls for a split.

`loft yard assembly size` takes a required `--criteria`, and criteria count toward every size. A
read gives the spec diff's `measure`, beside the intent's size and for each part of a main
Assembly, and a `flag` where it calls for a split or a change of the split; the page and the pane
show both. A file directly in a top-level folder now counts as that folder's part, and the files at
the top as one.
