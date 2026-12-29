---
kind: changed
---
A main Assembly's brief at Build counts each sub-assembly's part of the spec diff and lists only the nodes of the main's own part.

The brief of a split feature's main no longer lists every node of a large spec diff: it gives, for
each sub-assembly, the nodes and decisions its part adds, changes and removes, and each node and
decision of the main's own part with its kind, label and name. A read of the main gives each part
by the keys of its nodes.
