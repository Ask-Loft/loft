---
kind: added
---
`loft yard assembly part` writes a sub-assembly's part of its main's approved spec diff onto its tree, so that a `spec-change` view of it holds the part alone.

Each node of the part is written as the main's approved spec diff has it, and every other node as
the base holds it. A new Component's Constraints go with the first part that brings the Component,
and the Requirements of an Interface go with each part whose nodes provide or require it. A
sub-assembly past Specify, or one whose main is unreachable or sent back since its approval, is
refused, and no file changes.
