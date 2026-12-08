//! The integration tests of the quality gate, as one binary: a module for each file beside this
//! one, and the modules they share. One binary is linked once, and checked once by the operating
//! system before its first run.

mod ci;
mod invocation;
