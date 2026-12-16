//! `cargo run -p plant-branch-rules`: reads the commits the branch checked out adds to its base,
//! and reports each that breaks a rule of the history, exiting 1 while any remains.

use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, io};

use clap::Parser;
use loft_ports::git::Git;
use plant_branch_rules::{bases_of, findings, read, report};

/// Holds the commits a branch adds to its base to the rules of the repository's history.
#[derive(Parser)]
#[command(name = "plant-branch-rules")]
struct Args {
    /// The base revision; by default the branch a pull request merges into, from
    /// `GITHUB_BASE_REF`, or `develop`, or `origin/develop` where `develop` names no commit.
    #[arg(long)]
    base: Option<String>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let bases = bases_of(args.base, env::var("GITHUB_BASE_REF").ok());
    let dir = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let commits = match read(&Git::default(), &dir, &bases) {
        Ok(commits) => commits,
        Err(refusal) => {
            eprintln!("branch-rules: {refusal}");
            return ExitCode::FAILURE;
        }
    };
    match report(&findings(&commits), &mut io::stderr()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) | Err(_) => ExitCode::FAILURE,
    }
}
