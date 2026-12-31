//! What a tool call consults (the Feature "Classify what a tool call consults"): the class of
//! each path it reads or edits, `spec` under the `spec/` of the known tree that holds it, `code`
//! elsewhere in that tree and `other` outside every known tree or within its `.git/` or
//! `.yard/`; the classes a shell command's reading programs read; and the `loft` subcommands it
//! runs. The Codex adapter gives a tool call's start these, and nothing else of its input. The
//! Claude mod's `consult.ts` and `shell.ts` follow the same rules, and both are held to the cases
//! in `plugins/claude/loft/tests/events/consult-cases.ts`. For the Claude Yard hook alone it also
//! tells whom a command's `loft yard` writes act for, and for an Assembly which declared check a
//! command runs and which programs one that runs none does; and for the guards, the commit and the rebases, merges and pulls a command runs,
//! whether it only reads, and where it acts.
//! Pure: no file is read.

mod acting;
mod brings;
mod checks;
mod commits;
mod only_reads;
mod patch;
mod paths;
mod places;
mod programs;
mod readers;
mod words;
mod writes;

pub use acting::{ActsFor, acts_for};
pub use brings::{Brings, Brought, Prior, brings};
pub use checks::runs_check;
pub use commits::{Commit, git_commit};
pub use only_reads::only_reads;
pub use patch::patched;
pub use paths::{Class, class_in, class_of, ordered};
pub use places::acts_at;
pub use programs::programs;
pub use readers::{read_paths, runs_in};
pub use words::{Word, commands_of, loft_names};
pub use writes::{Target, checker, shell_work};

#[cfg(test)]
mod tests;
