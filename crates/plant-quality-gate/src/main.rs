//! `cargo gate`: runs the repository's checks as CI runs them.

use std::env;
use std::io;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use plant_quality_gate::{Group, Options, gate};

/// Runs the checks that CI runs on every branch, in full or focused on a branch's changes.
#[derive(Debug, Parser)]
#[command(name = "cargo-gate", bin_name = "cargo gate", version)]
struct Arguments {
    /// Run only the steps and tests that the branch's changes since its merge base reach.
    #[arg(long)]
    focused: bool,
    /// The branch whose merge base with HEAD a focused run compares with.
    #[arg(
        long,
        value_name = "REVISION",
        default_value = "develop",
        requires = "focused"
    )]
    base: String,
    /// Run only the tests of this group.
    #[arg(long, value_enum)]
    group: Option<GroupName>,
    /// Print the command of each step that would run, and run none.
    #[arg(long)]
    dry_run: bool,
}

/// The groups of tests, by what they start.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum GroupName {
    /// The tests that start no process.
    InProcess,
    /// Every other test.
    Process,
}

impl From<GroupName> for Group {
    fn from(name: GroupName) -> Self {
        match name {
            GroupName::InProcess => Self::InProcess,
            GroupName::Process => Self::Process,
        }
    }
}

fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let options = Options {
        dry_run: arguments.dry_run,
        focused: arguments.focused.then_some(arguments.base),
        group: arguments.group.map(Group::from),
    };
    let dir = env::current_dir().unwrap_or_default();
    match gate(&options, &dir, &mut io::stdout(), &mut io::stderr()) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("cargo gate: {error}");
            ExitCode::from(1)
        }
    }
}
