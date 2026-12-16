---
kind: added
---
Contributors run CI's checks on their own machine with `cargo gate`, in full or focused on a branch's changes.

The quality gate joins the Software Plant as the crate `plant-quality-gate`, with a toolchain
simulator for its tests. `--focused` runs only the steps and tests a branch's changes reach, and
`--group in-process` only the tests that start no process.
