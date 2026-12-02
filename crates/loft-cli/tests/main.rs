//! The integration tests of the `loft` command line, as one binary: a module for each file beside
//! this one, and the modules they share. One binary is linked once, and checked once by the
//! operating system before its first run.

mod common;
mod conformance;
mod connect;
mod guards;
mod machine;
mod project;
mod release;
mod rules;
mod tree;
mod yard;
