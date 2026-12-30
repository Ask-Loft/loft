//! The integration tests of loftspec, as one binary: a module for each group of the tests, a
//! directory whose `mod.rs` declares its files, and the modules they share. One binary is linked
//! once, and checked once by the operating system before its first run.

mod common;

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
mod monitoring;
mod package;
