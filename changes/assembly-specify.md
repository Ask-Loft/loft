---
kind: added
---
An Assembly's spec diff is pinned when the person approves it, and the person can send an Assembly back to an earlier station.

The approval of `spec-approved` follows a `spec-change` view of the tree's state root, and
`loft yard read` gives its blast radius and counts. Past Specify, an edit or commit under `spec/`
is refused at any guard level. `loft yard assembly back --to <station> --reason` records a return;
a rejection names its station, the current one by default. The guards read an approval a return
unpassed as a rejection. An Assembly leaves its station only once nothing waits on the person.
