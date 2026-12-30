---
kind: added
---
`loft yard assembly part` writes a sub-assembly's part of its main's approved spec diff onto its tree, so that a `spec-change` view of it holds the part alone.

The part's nodes are written as the main's approved spec diff has them, the base's labels filling
any it lacks, the rest as the base holds it. A part carries the Constraints of each new
Component it first brings, the Requirements of each Interface it provides or requires, and each new
node its nodes mention. It is refused, writing nothing, for a sub-assembly past Specify, a main
unreachable or sent back since its approval, or a label another node holds.
