---
kind: fixed
---
A merge that falls back to one side's version after a record changes kind now reports the conflicts it found.

For example, when two branches turn an Option into different kinds of Driver, the merge used to take ours silently.
It now keeps the conflicts for you to settle, and the merge driver exits with status 1.
