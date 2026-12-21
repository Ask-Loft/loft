//! The unused-exports check of the Software Plant: it reads rust-analyzer's SCIP indexes of the
//! workspace, one for each platform its code is compiled for, and reports each item that an internal crate exports and no code of the workspace,
//! its tests included, refers to.
//!
//! rustc's `dead_code` lint already reports an unused item that its crate does not export; an
//! exported item counts as used whether or not any code uses it. The index holds every reference
//! in the workspace, so an exported item with none is one no code uses. `loftspec` and
//! `loftspec-store` are public libraries whose exports others use, and the check leaves them out.
//!
//! This crate is equipment of the repository: it is never published and never a dependency of a
//! published crate.

mod analyzer;
mod inert;
mod rules;

pub use analyzer::{PLATFORMS, indexes_of, scip};
pub use rules::{EXEMPT, Finding, findings, report};
