//! The `--format` argument every command takes, which asks for one JSON document on standard
//! output in place of the text a person reads.

use clap::{Args, ValueEnum};

/// The form a command prints its result in, where `--format` names one.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Json,
}

/// The output a command prints, which every command takes.
#[derive(Args)]
pub struct Output {
    // Specified by RQ-155.
    /// Print one JSON document on standard output.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<Format>,
}

impl Output {
    pub fn json(&self) -> bool {
        self.format == Some(Format::Json)
    }
}
