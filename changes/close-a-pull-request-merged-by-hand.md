---
kind: fixed
---
A pull request recorded as open can be recorded as closed after its branch was merged by hand.

`loft yard assembly pr --state closed` refused such a pull request because the Assembly read as
shipped, and its Ship cycle stayed open. It now records the closing and, with it, the merge the base
branch shows. A merge recorded already stays as it is.
