//! The branch check of the Software Plant: it reads, through git, the commits a branch adds to
//! its base and reports each that breaks a rule of this repository's history, which no single
//! tree shows. A change of the specification is committed alone, a branch commits its
//! specification before the code that meets it, and only a release adds a version's entry to
//! `CHANGELOG.md`.
//!
//! This crate is equipment of the repository: it is never published and never a dependency of a
//! published crate.

mod history;
mod rules;

pub use history::{DEFAULT_BASE, Refusal, base_of, read};
pub use rules::{Commit, Finding, History, findings, report};
