---
kind: fixed
---
An approved spec diff now leads to the commit that holds its state, so `spec/` committed after the approval needs no second approval.

The pin keeps the view's state root alone, and each read, brief, sub-assembly's part and main's
return takes the earliest commit of the branch since its merge base whose `spec/` holds it, or says
that none holds it yet. A commit of `spec/` past Specify goes through where it holds the pinned
state root. Yard Log written by an earlier `loft` keeps reading.
