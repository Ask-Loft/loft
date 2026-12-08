//! The toolchain simulator: a program that stands in for a program of the developer toolchain,
//! such as `cargo`, `npm` or `claude`, when the quality gate's tests run the gate. A test
//! installs it under each program's name in a directory of its own, which it puts first on the
//! search path of the binary under test, or places it at a path, such as a repository's
//! `scripts/deslop.sh`. It answers each call as the scenario scripts the program: by the longest
//! scripted start of the call's arguments, with a status and output. It records each call, and
//! an unscripted call exits 2 and names itself.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::install::toolchain_executable;

/// The variable that names the scenario's directory to the simulator.
pub const SCENARIO_ENV: &str = "SOFTWARE_PLANT_TOOLCHAIN";
/// The file of the scenario's directory that holds the scenario.
const SCENARIO_FILE: &str = "toolchain-scenario.json";
/// The file of the scenario's directory that records each call, one JSON object a line.
const CALLS_FILE: &str = "toolchain-calls";
/// The directory, inside the scenario's, that holds a copy of the simulator for each program.
const BIN: &str = "bin";

/// What a call answers: its exit status and what it prints.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolReply {
    pub code: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stdout: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stderr: String,
}

impl ToolReply {
    /// A reply that exits with `code` and prints nothing.
    #[must_use]
    pub fn exits(code: i32) -> Self {
        Self {
            code,
            ..Self::default()
        }
    }

    /// The same reply, printing `text` on standard output.
    #[must_use]
    pub fn stdout(mut self, text: &str) -> Self {
        text.clone_into(&mut self.stdout);
        self
    }

    /// The same reply, printing `text` on standard error.
    #[must_use]
    pub fn stderr(mut self, text: &str) -> Self {
        text.clone_into(&mut self.stderr);
        self
    }
}

/// One scripted answer: the arguments a call starts with, and its reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Answer {
    start: Vec<String>,
    reply: ToolReply,
}

/// The programs a test scripts, each with its answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolchainScenario {
    programs: BTreeMap<String, Vec<Answer>>,
}

/// One call the simulator answered or refused: the program's name, its arguments and the
/// directory it ran in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolCall {
    pub program: String,
    pub args: Vec<String>,
    pub dir: PathBuf,
}

/// A scenario written into a directory, with a copy of the simulator for each program it names.
#[derive(Debug, Clone)]
pub struct InstalledToolchain {
    dir: PathBuf,
}

impl ToolchainScenario {
    /// The same scenario, in which a call of `program` whose arguments start with `start` answers
    /// `reply`, unless a longer scripted start matches the call too.
    #[must_use]
    pub fn answering(mut self, program: &str, start: &[&str], reply: ToolReply) -> Self {
        self.programs
            .entry(program.to_owned())
            .or_default()
            .push(Answer {
                start: start.iter().map(|arg| (*arg).to_owned()).collect(),
                reply,
            });
        self
    }

    /// Writes the scenario into `dir`, with the simulator in `dir/bin` under the name of each
    /// program it names and no other, and forgets the programs and the calls of an earlier one.
    ///
    /// # Panics
    ///
    /// The scenario or a copy cannot be written.
    #[must_use]
    pub fn install(&self, dir: &Path) -> InstalledToolchain {
        let bin = dir.join(BIN);
        let _ = fs::remove_dir_all(&bin);
        fs::create_dir_all(&bin).expect("the toolchain's directory is created");
        let text = serde_json::to_string(self).expect("the scenario serializes");
        fs::write(dir.join(SCENARIO_FILE), text).expect("the toolchain scenario is written");
        let _ = fs::remove_file(dir.join(CALLS_FILE));
        let installed = InstalledToolchain {
            dir: dir.to_path_buf(),
        };
        for program in self.programs.keys() {
            installed.place(&bin.join(program));
        }
        installed
    }

    /// The reply the scenario scripts for `program` called with `args`: the answer with the
    /// longest start that the arguments begin with.
    fn reply(&self, program: &str, args: &[String]) -> Option<&ToolReply> {
        self.programs
            .get(program)?
            .iter()
            .filter(|answer| args.starts_with(&answer.start))
            .max_by_key(|answer| answer.start.len())
            .map(|answer| &answer.reply)
    }
}

impl InstalledToolchain {
    /// The directory that holds a copy of the simulator for each program the scenario names.
    #[must_use]
    pub fn search_path(&self) -> PathBuf {
        self.dir.join(BIN)
    }

    /// Links the simulator to `path`, or copies it where no link can be made, and it answers
    /// there as the program its file name names. A file already at `path` is replaced, never
    /// written through: it may be a link to the simulator itself.
    ///
    /// # Panics
    ///
    /// Neither a link nor a copy can be written.
    pub fn place(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the program's directory is created");
        }
        let _ = fs::remove_file(path);
        if fs::hard_link(toolchain_executable(), path).is_err() {
            fs::copy(toolchain_executable(), path).expect("the simulator is copied");
        }
    }

    /// Gives `command` a search path whose only programs are the scenario's, and the scenario.
    pub fn apply<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("PATH", self.search_path())
            .env(SCENARIO_ENV, &self.dir)
    }

    /// Each call the simulator received since the scenario was installed, in order.
    ///
    /// # Panics
    ///
    /// A recorded call is not one the simulator wrote.
    #[must_use]
    pub fn calls(&self) -> Vec<ToolCall> {
        fs::read_to_string(self.dir.join(CALLS_FILE))
            .map(|text| {
                text.lines()
                    .map(|line| serde_json::from_str(line).expect("each call is a JSON object"))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Answers `program` called with `args` in `cwd` as the scenario in `dir` scripts it, writing
/// its output to `out` and `err`, and gives its exit status.
///
/// # Errors
///
/// The scenario cannot be read, or the output cannot be written.
pub fn run(
    dir: &Path,
    call: &ToolCall,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<i32> {
    let mut calls = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(CALLS_FILE))?;
    writeln!(calls, "{}", serde_json::to_string(call)?)?;
    let text = fs::read_to_string(dir.join(SCENARIO_FILE))?;
    let scenario: ToolchainScenario = serde_json::from_str(&text)?;
    let Some(reply) = scenario.reply(&call.program, &call.args) else {
        let mut words = vec![call.program.clone()];
        words.extend(call.args.iter().cloned());
        writeln!(
            err,
            "toolchain simulator: the scenario scripts no answer for `{}`",
            words.join(" ")
        )?;
        return Ok(2);
    };
    out.write_all(reply.stdout.as_bytes())?;
    err.write_all(reply.stderr.as_bytes())?;
    Ok(reply.code)
}
