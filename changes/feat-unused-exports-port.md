---
kind: changed
---
The unused-exports check's tests no longer need rust-analyzer, and the quality gate and CI hold its simulator to the real one.

A rust-analyzer simulator of the Software Plant stands in for it in the check's tests, and the
gate's new unused-exports contract step runs the contract's real half. Each run of the check
indexes in a directory of its own, removes what a stopped run left there, and refuses an index
that rust-analyzer left unusable.
