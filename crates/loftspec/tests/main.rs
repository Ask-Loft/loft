//! The integration tests of loftspec, as one binary: a module for each file beside
//! this one, and the modules they share. One binary is linked once, and checked once by the
//! operating system before its first run.

mod common;
#[path = "support/oracle.rs"]
mod oracle;

mod change;
mod check;
mod codec;
mod compare;
mod documents;
mod entry_points;
mod hash;
mod interop;
mod labels;
mod model;
mod package;
