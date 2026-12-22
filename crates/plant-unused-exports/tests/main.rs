//! The unused-exports check's tests: its rules over indexes the tests write, its report, the check
//! as it ships in front of the rust-analyzer simulator, and the simulator's contract suite, whose
//! real half runs rust-analyzer itself on demand.

mod check;
mod contract;
mod index;
mod report;
mod rules;
mod scratch;
