---
kind: added
---
An Interface is a new kind of node: a promise made at a boundary, kept in
`spec/interfaces/<slug>.yaml`.

It holds Requirements, Constraints and Quality Attributes of its own, and a Component `provides`
the Interfaces it keeps and `requires` those it relies on. A publish labels them `IF`. `loft check`
warns of an Interface with no Requirement (`V2-012`) and notes one that no Component names
(`V2-013`). `loft render`, `find`, `status`, `review` and the Yard page show them, and a document
without one hashes as before.
