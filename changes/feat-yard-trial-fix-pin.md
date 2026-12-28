---
kind: fixed
---
An approved spec diff now leads to the commit that holds its state, after a later commit of `spec/` or a rebase, so it needs no second approval.

The pin keeps the view's state root alone, and each read, brief, sub-assembly's part and main's
return takes the earliest commit of the branch since its merge base whose `spec/` holds it, or says
that none holds it yet. A commit of `spec/` past Specify goes through at the pinned state. A move of
the base that changes the specification touches a main until each sub-assembly has taken its part.
Yard Log written by an earlier `loft` keeps reading.
