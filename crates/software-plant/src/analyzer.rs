//! The rust-analyzer simulator: a program that stands in for rust-analyzer when the
//! unused-exports check's tests run the check. A test installs it as `rust-analyzer` in a
//! directory of its own, which it puts first on the search path of the binary under test, and
//! scripts for each platform's target the answer to `rust-analyzer scip`: an index, whose bytes
//! it writes unchanged at the path that `--output` names, or a failure, with an exit status and
//! the text of its standard error. It reads the target from the configuration that
//! `--config-path` names, as rust-analyzer does, and records the arguments of each call; a call
//! it has no answer for exits 2 and names itself. A scenario without rust-analyzer installs no
//! program, as on a machine where the component is missing.

use std::collections::BTreeMap;
use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::install::{BIN, analyzer_executable, place, prepare, record, recorded};

/// The variable that names the scenario's directory to the simulator.
pub const SCENARIO_ENV: &str = "SOFTWARE_PLANT_RUST_ANALYZER";
/// The file of the scenario's directory that holds the scenario.
const SCENARIO_FILE: &str = "rust-analyzer-scenario.json";
/// The file of the scenario's directory that records the arguments of each call, one JSON array
/// a line.
const CALLS_FILE: &str = "rust-analyzer-calls";

/// What a call for one target answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
enum Answer {
    /// Writes these bytes at the path that `--output` names, and exits 0.
    Index(Vec<u8>),
    /// Prints `stderr` on standard error, exits with `code`, and writes no index.
    Fails { code: i32, stderr: String },
}

/// Whether rust-analyzer is installed, and the answer of each target a test scripts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalyzerScenario {
    installed: bool,
    answers: BTreeMap<String, Answer>,
}

impl Default for AnalyzerScenario {
    /// rust-analyzer installed, with no answer scripted yet.
    fn default() -> Self {
        Self {
            installed: true,
            answers: BTreeMap::new(),
        }
    }
}

/// A scenario written into a directory, with the simulator in it unless rust-analyzer is
/// missing.
#[derive(Debug, Clone)]
pub struct InstalledAnalyzer {
    dir: PathBuf,
}

impl AnalyzerScenario {
    /// A machine without rust-analyzer: installing it puts no program on the search path.
    #[must_use]
    pub fn missing() -> Self {
        Self {
            installed: false,
            ..Self::default()
        }
    }

    /// The same scenario, in which a call for `target` writes `index` and exits 0.
    #[must_use]
    pub fn indexing(mut self, target: &str, index: &[u8]) -> Self {
        self.answers
            .insert(target.to_owned(), Answer::Index(index.to_vec()));
        self
    }

    /// The same scenario, in which a call for `target` prints `stderr`, exits with `code` and
    /// writes no index.
    #[must_use]
    pub fn failing(mut self, target: &str, code: i32, stderr: &str) -> Self {
        let stderr = stderr.to_owned();
        self.answers
            .insert(target.to_owned(), Answer::Fails { code, stderr });
        self
    }

    /// Writes the scenario into `dir`, with the simulator in `dir/bin` as `rust-analyzer` unless
    /// the scenario is missing it, and forgets the calls of an earlier one.
    ///
    /// # Panics
    ///
    /// The scenario or the simulator cannot be written.
    #[must_use]
    pub fn install(&self, dir: &Path) -> InstalledAnalyzer {
        let bin = prepare(dir, SCENARIO_FILE, self, CALLS_FILE);
        if self.installed {
            place(
                analyzer_executable(),
                &bin.join(format!("rust-analyzer{EXE_SUFFIX}")),
            );
        }
        InstalledAnalyzer {
            dir: dir.to_path_buf(),
        }
    }

    /// The answer the scenario scripts for a call with `args`, and the path of the index the
    /// call names: none unless the call is `scip` with a configuration whose target it scripts.
    fn answer<'a>(&'a self, args: &'a [String]) -> Option<(&'a Answer, &'a Path)> {
        let (config, output) = scip(args)?;
        Some((self.answers.get(&target(config)?)?, output))
    }
}

impl InstalledAnalyzer {
    /// The directory that holds the simulator as `rust-analyzer`, or nothing where the scenario
    /// is missing it.
    #[must_use]
    pub fn search_path(&self) -> PathBuf {
        self.dir.join(BIN)
    }

    /// Gives `command` a search path whose only program is the simulator, and the scenario.
    pub fn apply<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("PATH", self.search_path())
            .env(SCENARIO_ENV, &self.dir)
    }

    /// The arguments of each call the simulator received since the scenario was installed, in
    /// order.
    ///
    /// # Panics
    ///
    /// A recorded call is not one the simulator wrote.
    #[must_use]
    pub fn calls(&self) -> Vec<Vec<String>> {
        recorded(&self.dir.join(CALLS_FILE))
    }
}

/// Answers `rust-analyzer` called with `args` as the scenario in `dir` scripts it, writing its
/// standard error to `err`, and gives its exit status.
///
/// # Errors
///
/// The call cannot be recorded, the scenario cannot be read, the index cannot be written, or
/// `err` cannot be written.
pub fn run(dir: &Path, args: &[String], err: &mut impl Write) -> io::Result<i32> {
    record(&dir.join(CALLS_FILE), &args)?;
    let text = fs::read_to_string(dir.join(SCENARIO_FILE))?;
    let scenario: AnalyzerScenario = serde_json::from_str(&text)?;
    match scenario.answer(args) {
        Some((Answer::Index(bytes), output)) => {
            fs::write(output, bytes)?;
            Ok(0)
        }
        Some((Answer::Fails { code, stderr }, _)) => {
            err.write_all(stderr.as_bytes())?;
            Ok(*code)
        }
        None => {
            writeln!(
                err,
                "rust-analyzer simulator: the scenario scripts no answer for `rust-analyzer {}`",
                args.join(" ")
            )?;
            Ok(2)
        }
    }
}

/// The configuration's path and the index's of a call `scip <workspace> --config-path <file>
/// --output <file>`, its options in either order; none for any other call.
fn scip(args: &[String]) -> Option<(&Path, &Path)> {
    let [scip, _workspace, first, first_value, second, second_value] = args else {
        return None;
    };
    if scip != "scip" {
        return None;
    }
    let (config, output) = match (first.as_str(), second.as_str()) {
        ("--config-path", "--output") => (first_value, second_value),
        ("--output", "--config-path") => (second_value, first_value),
        _ => return None,
    };
    Some((Path::new(config), Path::new(output)))
}

/// The target that the configuration at `path` names, as `{"cargo":{"target":"…"}}`.
fn target(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let config: serde_json::Value = serde_json::from_str(&text).ok()?;
    config["cargo"]["target"].as_str().map(str::to_owned)
}
