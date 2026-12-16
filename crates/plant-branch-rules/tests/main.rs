//! The integration tests of the branch check, as one binary: its rules over histories the tests
//! write, its report, its reading of a branch through the git simulator, the binary run on the
//! simulator, and the git contract that holds the simulator to real git.

mod binary;
mod fixture;
mod git_contract;
mod history;
mod report;
mod rules;
