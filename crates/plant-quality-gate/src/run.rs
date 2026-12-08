//! Running the quality gate: every step from the repository's top directory, each after the one
//! before it whether that one passed or not, and a report of the steps that failed.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use loft_ports::git::{Git, outside_a_repository};

use crate::steps::{Need, STEPS, Step};

/// What a run of the gate was asked to do.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Print the command of each step that would run, and run none.
    pub dry_run: bool,
}

/// Why a step failed.
#[derive(Debug)]
enum Failure {
    /// What the step needs is missing; the instruction provides it.
    Missing(&'static str),
    /// The command exited with this status, or none when a signal ended it.
    Exited(Option<i32>),
    /// The command could not be started.
    Unstarted(io::Error),
}

/// The repository's top directory, from `dir`.
fn top_level(git: &Git, dir: &Path) -> Result<PathBuf, String> {
    let output = git
        .run(dir, &["rev-parse", "--show-toplevel"])
        .map_err(|error| format!("git cannot be run: {error}"))?;
    if outside_a_repository(&output) {
        return Err("the quality gate needs a repository; run it inside one".to_owned());
    }
    if !output.status.success() {
        return Err(format!(
            "git cannot name the repository's top directory: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(PathBuf::from(
        String::from_utf8_lossy(&output.stdout).trim_end(),
    ))
}

/// The step's command as a person would type it from the top directory.
fn shown(step: &Step) -> String {
    if step.dir.is_empty() {
        step.command.to_owned()
    } else {
        format!("cd {} && {}", step.dir, step.command)
    }
}

/// Whether a program named `name` lies on the search path.
fn on_search_path(name: &str) -> bool {
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path)
            .any(|dir| dir.join(name).is_file() || dir.join(format!("{name}.exe")).is_file())
    })
}

/// The instruction for what the step needs, when it is missing.
fn missing(root: &Path, need: Need) -> Option<&'static str> {
    match need {
        Need::Nothing => None,
        Need::Program { name, instruction } => (!on_search_path(name)).then_some(instruction),
        Need::Directory { path, instruction } => (!root.join(path).is_dir()).then_some(instruction),
    }
}

/// Runs one step from `root`.
fn run_step(root: &Path, step: &Step) -> Result<(), Failure> {
    if let Some(instruction) = missing(root, step.needs) {
        return Err(Failure::Missing(instruction));
    }
    let mut words = step.command.split(' ');
    let program = words.next().unwrap_or_default();
    let mut command = if program.contains('/') {
        Command::new(root.join(program))
    } else {
        Command::new(program)
    };
    command.args(words).current_dir(root.join(step.dir));
    let home = step.fresh_home.then(|| {
        env::temp_dir().join(format!(
            "plant-quality-gate-{}-{}",
            process::id(),
            step.name
        ))
    });
    if let Some(home) = &home {
        fs::create_dir_all(home).map_err(Failure::Unstarted)?;
        command.env("HOME", home);
    }
    let status = command.status();
    if let Some(home) = &home {
        let _ = fs::remove_dir_all(home);
    }
    let status = status.map_err(Failure::Unstarted)?;
    if status.success() {
        Ok(())
    } else {
        Err(Failure::Exited(status.code()))
    }
}

/// Lists each failed step with why it failed.
fn report(err: &mut impl Write, ran: usize, failures: &[(&Step, Failure)]) -> io::Result<()> {
    if failures.is_empty() {
        return writeln!(err, "cargo gate: all {ran} steps passed");
    }
    writeln!(err, "cargo gate: {} of {ran} steps failed:", failures.len())?;
    for (step, failure) in failures {
        let why = match failure {
            Failure::Missing(instruction) => format!("missing what it needs; {instruction}"),
            Failure::Exited(Some(code)) => format!("exit status {code}"),
            Failure::Exited(None) => "ended by a signal".to_owned(),
            Failure::Unstarted(error) => format!("could not start: {error}"),
        };
        writeln!(err, "  {} (`{}`): {why}", step.name, shown(step))?;
    }
    Ok(())
}

/// Runs the quality gate from `dir` as `options` ask, and gives its exit status: 0 when every
/// step passed, 1 when a step failed or the gate could not run.
///
/// # Errors
///
/// The report cannot be written.
pub fn gate(
    options: &Options,
    dir: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    let root = match top_level(&Git::default(), dir) {
        Ok(root) => root,
        Err(message) => {
            writeln!(err, "cargo gate: {message}")?;
            return Ok(1);
        }
    };
    let steps: Vec<&Step> = STEPS.iter().collect();
    if options.dry_run {
        for step in &steps {
            writeln!(out, "{}", shown(step))?;
        }
        return Ok(0);
    }
    let mut failures = Vec::new();
    for step in &steps {
        writeln!(err, "==> {}", shown(step))?;
        if let Err(failure) = run_step(&root, step) {
            failures.push((*step, failure));
        }
    }
    report(err, steps.len(), &failures)?;
    Ok(u8::from(!failures.is_empty()))
}
