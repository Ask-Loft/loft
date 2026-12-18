//! The events and the jobs' steps of a CI workflow, as the guard that holds the quality gate equal
//! to CI reads them. The reader takes the subset of YAML that the repository's workflows are written in: a
//! job is a key indented by two spaces under `jobs:`, its steps are the items of its `steps:`
//! list, and a step's `run:` is one line or a literal block (`|`) of several.

use std::iter::Peekable;

/// One step of a job: what it runs, its condition and where it runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CiStep {
    /// The lines of the step's `run:`, each a command, comments and blank lines left out.
    pub run: Vec<String>,
    /// The step's `if:` condition.
    pub condition: Option<String>,
    /// The step's own `working-directory:`, or the job's default for `run:`.
    pub working_directory: Option<String>,
}

/// The value of `key` on a line that starts with it, after its colon and a space.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key)?.strip_prefix(':').map(str::trim)
}

/// The number of spaces that start `line`.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The lines of `workflow`, each still indented, with comments and blank lines left out.
fn lines(workflow: &str) -> impl Iterator<Item = &str> {
    workflow
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
}

/// The lines under the top-level key `key` of `workflow`.
fn section<'a>(workflow: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    lines(workflow)
        .skip_while(move |line| line.trim_end() != key)
        .skip(1)
        .take_while(|line| indent(line) > 0)
}

/// The lines under the key `name` of the section `key`, indented deeper than it; nothing where
/// the section has no such key.
fn entry<'a>(workflow: &'a str, key: &str, name: &str) -> Option<Vec<&'a str>> {
    let name = format!("  {name}:");
    let mut lines = section(workflow, key).skip_while(|line| line.trim_end() != name);
    lines.next()?;
    Some(lines.take_while(|line| indent(line) > 2).collect())
}

/// The lines of the job `name` of `workflow`; none where the workflow has no such job.
fn job_lines<'a>(workflow: &'a str, name: &str) -> Vec<&'a str> {
    entry(workflow, "jobs:", name).unwrap_or_default()
}

/// The names of `workflow`'s jobs, in order.
#[must_use]
pub fn jobs(workflow: &str) -> Vec<&str> {
    section(workflow, "jobs:")
        .filter(|line| indent(line) == 2)
        .map(|line| line.trim().trim_end_matches(':'))
        .collect()
}

/// The settings of the job `name` of `workflow` itself, such as `runs-on: ubuntu-latest`, each as
/// its first line, trimmed; none where the workflow has no such job.
#[must_use]
pub fn settings<'a>(workflow: &'a str, name: &str) -> Vec<&'a str> {
    job_lines(workflow, name)
        .into_iter()
        .filter(|line| indent(line) <= 4)
        .map(str::trim)
        .collect()
}

/// All of `workflow` but what lies under its `jobs:`, each line still indented: what starts it, and
/// any other key that could hold back or cancel a run.
#[must_use]
pub fn outside_jobs(workflow: &str) -> Vec<&str> {
    let mut in_jobs = false;
    lines(workflow)
        .filter(|line| {
            let top = indent(line) == 0;
            if top {
                in_jobs = line.trim_end() == "jobs:";
            }
            top || !in_jobs
        })
        .collect()
}

/// The trimmed lines of the event `name` that starts `workflow`, which narrow it; nothing where
/// no such event starts it.
#[must_use]
pub fn event<'a>(workflow: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let lines = entry(workflow, "on:", name)?;
    Some(lines.into_iter().map(str::trim).collect())
}

/// The default `working-directory` of the job's `run:` steps, under `defaults: run:`.
fn default_directory(lines: &[&str]) -> Option<String> {
    let defaults = lines.iter().position(|line| line.trim() == "defaults:")?;
    lines[defaults + 1..]
        .iter()
        .take_while(|line| indent(line) > 4)
        .find_map(|line| value(line.trim(), "working-directory"))
        .map(str::to_owned)
}

/// The lines of the job's key `key`, those after it and indented deeper than it.
fn under<'a, 'b>(lines: &'b [&'a str], key: &str) -> &'b [&'a str] {
    let Some(start) = lines.iter().position(|line| line.trim() == key) else {
        return &[];
    };
    let depth = indent(lines[start]);
    let rest = &lines[start + 1..];
    let end = rest
        .iter()
        .position(|line| indent(line) <= depth)
        .unwrap_or(rest.len());
    &rest[..end]
}

/// Splits the job's `steps:` list into the lines of each item, the first without its `- `.
fn items<'a>(lines: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut items: Vec<Vec<&str>> = Vec::new();
    let mut item_indent = None;
    for line in under(lines, "steps:") {
        let trimmed = line.trim_start();
        let at = indent(line);
        if let Some(first) = trimmed.strip_prefix("- ")
            && item_indent.is_none_or(|item| at == item)
        {
            item_indent = Some(at);
            items.push(vec![first]);
        } else if let Some(item) = items.last_mut() {
            item.push(line);
        }
    }
    items
}

/// The lines of a literal block, those indented as deep as its first line or deeper, trimmed.
fn block<'a>(lines: &mut Peekable<impl Iterator<Item = &'a str>>) -> Vec<String> {
    let depth = lines.peek().map_or(0, |line| indent(line));
    let mut block = Vec::new();
    while let Some(line) = lines.next_if(|line| depth > 0 && indent(line) >= depth) {
        block.push(line.trim().to_owned());
    }
    block
}

/// Reads one step from its lines.
fn step(lines: &[&str], default: Option<&String>) -> CiStep {
    let mut step = CiStep {
        working_directory: default.cloned(),
        ..CiStep::default()
    };
    let mut lines = lines.iter().copied().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(run) = value(trimmed, "run") {
            if run == "|" {
                step.run.extend(block(&mut lines));
            } else {
                step.run.push(run.to_owned());
            }
        } else if let Some(condition) = value(trimmed, "if") {
            step.condition = Some(condition.to_owned());
        } else if let Some(dir) = value(trimmed, "working-directory") {
            step.working_directory = Some(dir.to_owned());
        }
    }
    step
}

/// The variables the job `name` of `workflow` sets for each of its steps, under its own `env:`,
/// each with its value unquoted.
#[must_use]
pub fn env(workflow: &str, name: &str) -> Vec<(String, String)> {
    let lines = job_lines(workflow, name);
    let job = lines
        .iter()
        .position(|line| indent(line) == 4 && line.trim() == "env:")
        .map_or(&[][..], |start| under(&lines[start..], "env:"));
    job.iter()
        .filter_map(|line| line.trim().split_once(": "))
        .map(|(name, value)| (name.to_owned(), value.trim_matches('"').to_owned()))
        .collect()
}

/// The steps of the job `name` of `workflow`, in order; none where the workflow has no such job.
#[must_use]
pub fn steps(workflow: &str, name: &str) -> Vec<CiStep> {
    let lines = job_lines(workflow, name);
    let default = default_directory(&lines);
    items(&lines)
        .iter()
        .map(|item| step(item, default.as_ref()))
        .collect()
}
