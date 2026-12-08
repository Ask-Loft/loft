//! The quality gate of the Software Plant: one command, `cargo gate`, that runs on a developer's
//! machine the checks CI runs on every branch and pull request, in full or focused on a branch's changes.
//!
//! This crate is equipment of the repository: it is never published and never a dependency of a
//! published crate.

pub mod changes;
pub mod ci;
pub mod plan;
mod run;
pub mod selection;
pub mod steps;
mod turn;

pub use plan::Group;
pub use run::{Options, gate};
pub use turn::TESTS_LOCK;
