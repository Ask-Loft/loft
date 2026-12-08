---
kind: added
---
The quality gate and CI check a branch's commits against the rules of the history, and the gate runs one test step per machine at a time.

The Plant crate `plant-branch-rules` reports a commit that changes `spec/`, or v1's reference
outputs, with other files; code committed before a branch's first change of `spec/`, reading
each merged branch on its own; and a changelog entry for a version `loft` does not have at its
commit. A second `cargo gate` waits while another's tests run, and each v1 reference output keeps
its recorded SHA-256.
