//! Running the quality gate: every step from the repository's top directory, each after the one
//! before it whether that one passed or not, and a report of the steps that failed.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use loft_ports::git::{BaseRefusal, Git};

use crate::changes::{changed_paths, top_level};
use crate::plan::{Group, Planned, plan};
use crate::steps::Need;
use crate::turn;

/// What a run of the gate was asked to do.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Print the command of each step that would run, and run none.
    pub dry_run: bool,
    /// Focus the run on the paths the branch changed since its merge base with this base.
    pub focused: Option<String>,
    /// Run only the tests of this group.
    pub group: Option<Group>,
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

/// The repository's top directory from `dir`, and, for a run focused on `base`, the paths the
/// branch changed since its merge base with it.
fn locate(
    git: &Git,
    dir: &Path,
    base: Option<&str>,
) -> Result<(PathBuf, Option<BTreeSet<String>>), BaseRefusal> {
    let root = top_level(git, dir)?;
    let changed = base
        .map(|base| changed_paths(git, &root, base))
        .transpose()?;
    Ok((root, changed))
}

/// Runs one planned step from `root`.
fn run_step(root: &Path, planned: &Planned) -> Result<(), Failure> {
    let step = planned.step;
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
    command
        .args(words)
        .args(&planned.extra)
        .envs(step.env.iter().copied())
        .current_dir(root.join(step.dir));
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
fn report(err: &mut impl Write, ran: usize, failures: &[(&Planned, Failure)]) -> io::Result<()> {
    if failures.is_empty() {
        return writeln!(err, "cargo gate: all {ran} steps passed");
    }
    writeln!(err, "cargo gate: {} of {ran} steps failed:", failures.len())?;
    for (planned, failure) in failures {
        let why = match failure {
            Failure::Missing(instruction) => format!("missing what it needs; {instruction}"),
            Failure::Exited(Some(code)) => format!("exit status {code}"),
            Failure::Exited(None) => "ended by a signal".to_owned(),
            Failure::Unstarted(error) => format!("could not start: {error}"),
        };
        writeln!(
            err,
            "  {} (`{}`): {why}",
            planned.step.name,
            planned.shown()
        )?;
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
    let (root, changed) = match locate(&Git::default(), dir, options.focused.as_deref()) {
        Ok(located) => located,
        Err(refusal) => {
            writeln!(err, "cargo gate: {refusal}")?;
            return Ok(1);
        }
    };
    if let (Some(base), Some(paths)) = (&options.focused, &changed) {
        writeln!(
            err,
            "cargo gate: {} paths changed since `{base}`",
            paths.len()
        )?;
    }
    let planned = plan(&root, changed.as_ref(), options.group);
    let plan = match &options.focused {
        Some(base) => planned.with_base(base),
        None => planned,
    };
    for note in &plan.notes {
        writeln!(err, "cargo gate: {note}")?;
    }
    if options.dry_run {
        for planned in &plan.steps {
            writeln!(out, "{}", planned.shown())?;
        }
        return Ok(0);
    }
    let mut failures = Vec::new();
    for planned in &plan.steps {
        let _turn = if planned.step.tests {
            turn::take(&root, err)?
        } else {
            None
        };
        writeln!(err, "==> {}", planned.shown())?;
        if let Err(failure) = run_step(&root, planned) {
            failures.push((planned, failure));
        }
    }
    report(err, plan.steps.len(), &failures)?;
    Ok(u8::from(!failures.is_empty()))
}
