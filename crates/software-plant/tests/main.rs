//! The integration tests of the Software Plant, as one binary: a module for each file beside
//! this one, and the modules they share. One binary is linked once, and checked once by the
//! operating system before its first run.

mod analyzer;
mod clock;
#[cfg(unix)]
mod codex;
mod git;
mod git_base;
mod git_yard;
mod published;
mod reach;
mod real_git;
mod toolchain;
mod toolchain_contract;
