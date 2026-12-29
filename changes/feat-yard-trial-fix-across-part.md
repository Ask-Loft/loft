---
kind: added
---
`loft yard assembly part` writes a sub-assembly's part of its main's approved spec diff onto its tree, so that a `spec-change` view of it holds the part alone.

The part's nodes are written as the main's approved spec diff has them, with the base's label where
the main gives none, and the rest as the base holds it. A Component's Constraints go with the first
part that brings it, and an Interface's Requirements with each part that provides or requires it. A
part is refused, changing no file, for a sub-assembly past Specify, a main unreachable or sent back
since its approval, or a label another node holds.
