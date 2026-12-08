//! The branch check of the Software Plant: it reads, through git, the commits a branch adds to
//! its base and reports each that breaks a rule of this repository's history, which no single
//! tree shows. A change of the specification is committed alone, each branch the history brings
//! commits its specification before the code that meets it, and only a release adds a version's
//! entry to `CHANGELOG.md`.
//!
//! This crate is equipment of the repository: it is never published and never a dependency of a
//! published crate.

mod branches;
mod commit;
mod history;
mod rules;

pub use commit::{Changelog, Commit};
pub use history::{bases_of, read};
pub use rules::{Finding, findings, report};
