//! `cargo run -p plant-unused-exports`: indexes the workspace with rust-analyzer for Linux,
//! Windows and macOS, in a directory of the run's own under `target/unused-exports/`, removed
//! when the run ends, and reports each item an internal crate exports and no code uses, exiting
//! 1 while any remains.

use std::path::Path;
use std::process::ExitCode;
use std::{fs, io};

use plant_unused_exports::{EXEMPT, findings, indexes_of, report};

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let indexes = match indexes_of(&root, &root.join("target/unused-exports")) {
        Ok(indexes) => indexes,
        Err(why) => {
            eprintln!("unused-exports: {why}");
            return ExitCode::FAILURE;
        }
    };
    let source = |path: &str| fs::read_to_string(root.join(path)).ok();
    match report(&findings(&indexes, EXEMPT, source), &mut io::stderr()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) | Err(_) => ExitCode::FAILURE,
    }
}
