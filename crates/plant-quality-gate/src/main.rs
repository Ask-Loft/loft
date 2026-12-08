//! `cargo gate`: runs the repository's checks as CI runs them.

use clap::Parser;

/// Runs the checks that CI runs on every branch, in full or focused on a branch's changes.
#[derive(Debug, Parser)]
#[command(name = "cargo-gate", bin_name = "cargo gate", version)]
struct Arguments {}

fn main() {
    let _ = Arguments::parse();
}
