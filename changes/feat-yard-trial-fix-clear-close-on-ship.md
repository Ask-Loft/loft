---
kind: fixed
---
Shipping an Assembly closes its stages and tasks still open, so none stays active in a shipped Yard Log.

The write that records the merge, or that ships a main Assembly on its sub-assemblies' merges, marks
each active stage done and each planned one dropped, each active task done and each open task
dropped with the ship as its reason. An Assembly read as shipped because the base branch holds its
Yard Log reads them closed alike. The assembly skill plans no Ship task after the merge.
