//! `cargo run -p plant-unused-exports`: indexes the workspace with rust-analyzer and reports each
//! item an internal crate exports and no code uses, exiting 1 while any remains.

use std::io;
use std::path::Path;
use std::process::ExitCode;

use plant_unused_exports::{CHECKED, findings, index_of, report};

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let index = match index_of(&root) {
        Ok(index) => index,
        Err(why) => {
            eprintln!("unused-exports: {why}");
            return ExitCode::FAILURE;
        }
    };
    match report(&findings(&index, CHECKED), &mut io::stderr()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) | Err(_) => ExitCode::FAILURE,
    }
}
