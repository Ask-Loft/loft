//! The commands a run of the gate makes, decided before any runs: every step in full, or in a
//! focused run the steps the changes reach, the test step with the selection's filterset.

use std::collections::BTreeSet;
use std::path::Path;

use crate::selection::{Selection, select, triggered};
use crate::steps::{STEPS, Step};

/// One step as a run makes it: the step, and the arguments its command takes beyond its own.
#[derive(Debug, Clone)]
pub(crate) struct Planned {
    pub(crate) step: &'static Step,
    pub(crate) extra: Vec<String>,
}

impl Planned {
    /// The command as a person would type it from the top directory.
    #[must_use]
    pub(crate) fn shown(&self) -> String {
        let mut words = vec![self.step.command.to_owned()];
        words.extend(self.extra.iter().map(|arg| {
            if arg.contains([' ', '(', '|']) {
                format!("'{arg}'")
            } else {
                arg.clone()
            }
        }));
        let command = words.join(" ");
        if self.step.dir.is_empty() {
            command
        } else {
            format!("cd {} && {command}", self.step.dir)
        }
    }
}

/// The steps a run makes, and why it leaves any out.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub(crate) steps: Vec<Planned>,
    pub(crate) notes: Vec<String>,
}

impl Plan {
    /// The same plan for a run focused on `base`, which each step that checks the branch against
    /// its base takes as `--base`: after `--` where `cargo run` starts the step's program, which
    /// would otherwise read it as its own.
    #[must_use]
    pub(crate) fn with_base(mut self, base: &str) -> Self {
        for planned in self.steps.iter_mut().filter(|planned| planned.step.base) {
            let command = planned.step.command;
            if command.starts_with("cargo run ") && !command.contains(" -- ") {
                planned.extra.push("--".to_owned());
            }
            planned.extra.extend(["--base".to_owned(), base.to_owned()]);
        }
        self
    }

    /// The command of each step the run makes, in order, as a dry run prints it.
    #[must_use]
    pub fn commands(&self) -> Vec<String> {
        self.steps.iter().map(Planned::shown).collect()
    }

    /// Why the run leaves out each step it leaves out.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }
}

/// The arguments `step` takes in a focused run with `paths` changed and `selection` made, or why
/// the run leaves it out.
fn focused(
    step: &Step,
    paths: &BTreeSet<String>,
    selection: &Selection,
) -> Result<Vec<String>, String> {
    if !triggered(step, paths) {
        return Err(format!("{} left out: no change under its paths", step.name));
    }
    if !step.tests {
        return Ok(Vec::new());
    }
    if paths.is_empty() {
        return Err("no changed path, so the step that runs the tests does not run".to_owned());
    }
    Ok(selection
        .filterset()
        .map(|filterset| vec!["-E".to_owned(), filterset])
        .unwrap_or_default())
}

/// A group of the workspace's tests, by what they start: each is a nextest profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Group {
    /// The tests that start no process.
    InProcess,
    /// Every other test.
    Process,
}

impl Group {
    /// The name of the group and of its nextest profile.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::InProcess => "in-process",
            Self::Process => "process",
        }
    }
}

/// The arguments that run only the tests of `group`; on a `focused` run, where the group and the
/// focus may hold no test in common, which nextest would fail, the step passes.
fn grouped(group: Group, focused: bool) -> Vec<String> {
    let mut args = vec!["--profile".to_owned(), group.name().to_owned()];
    if focused {
        args.push("--no-tests=pass".to_owned());
    }
    args
}

/// The plan of a run from the top directory `root`: every step, or, where `changed` gives the
/// paths a focused run reads, the steps and tests those paths reach; where `group` names a group,
/// the test step runs only its tests, and passes on a focused run where they hold none of the
/// tests the focus selects.
#[must_use]
pub fn plan(root: &Path, changed: Option<&BTreeSet<String>>, group: Option<Group>) -> Plan {
    let mut plan = Plan::default();
    let selection = changed.map(|paths| (paths, select(root, paths)));
    for step in STEPS {
        let extra = match &selection {
            None => Ok(Vec::new()),
            Some((paths, selection)) => focused(step, paths, selection),
        };
        match extra {
            Ok(mut extra) => {
                if let Some(group) = group.filter(|_| step.tests) {
                    extra.splice(0..0, grouped(group, selection.is_some()));
                }
                plan.steps.push(Planned { step, extra });
            }
            Err(note) => plan.notes.push(note),
        }
    }
    plan
}
