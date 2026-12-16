---
kind: added
---
The quality gate and CI fail on a doc link that does not resolve, or on a public doc that links a private item.

They build the docs with `cargo doc --workspace --no-deps --document-private-items` after the
tests, and the workspace's lints deny each lint rustdoc warns on by default, so any `cargo doc`
fails the same way.
