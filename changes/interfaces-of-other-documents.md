---
kind: added
---
A connected document can rely on an Interface of another connected document through a pinned
copy of it.

`loft interface add <handle>:<label>` copies it from the other document's remote into
`spec/documents/<handle>/`, and `update`, `status`, `remove` and `login` keep the copies.
Components, mentions and decisions may name its nodes; `loft publish` confirms each copy with its
remote first, and `loft reconcile` takes in the criteria of an Interface a Component provides.
The output follows `loft-interface/1`.
