//! The quality gate holds as its steps the commands that CI's jobs `rust`, `architecture`, `page`
//! and `plugin` run on every branch or for every pull request, apart from those that install a
//! tool.

use std::fs;

use plant_quality_gate::ci::{CiStep, env, steps};
use plant_quality_gate::steps::{JOBS, STEPS};

use crate::workspace::root;

/// The line of a `run:` block that gives the plugin's steps a fresh home, as the gate's
/// `fresh_home` does.
const FRESH_HOME: &str = "export HOME=\"$(mktemp -d)\"";

/// The starts of the commands that install a tool, which the gate leaves to the developer; a line
/// is left out only where each command it joins is one of them.
const INSTALLS: &[&str] = &[
    "rustup toolchain install",
    "sudo apt-get",
    "scripts/deslop.sh install",
    "scripts/shear.sh install",
    "npm ci",
    "npm install --global",
];

/// One command as the guard compares it: its job, its directory, whether it runs with a fresh
/// home, the variables it runs with, and its words.
type Command = (String, String, bool, Vec<(String, String)>, String);

fn workflow() -> String {
    fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap()
}

/// The condition of a step that runs on `main` only.
const MAIN_ONLY: &str = "github.ref == 'refs/heads/main'";

/// The condition of a step that runs for a pull request only.
const PULL_REQUEST: &str = "github.event_name == 'pull_request'";

/// Whether a step runs on `main` only; any condition but the two the guard knows fails it, so
/// that a step it cannot place never leaves both comparisons unseen.
fn on_main_only(step: &CiStep) -> bool {
    match step.condition.as_deref() {
        None | Some(PULL_REQUEST) => false,
        Some(MAIN_ONLY) => true,
        Some(condition) => panic!(
            "the guard does not know on which branches a step with `if: {condition}` runs: \
             teach it, as it knows `{MAIN_ONLY}` and `{PULL_REQUEST}`"
        ),
    }
}

/// Whether `line` only installs tools: each command that `&&` or `;` joins in it starts as an
/// install does.
fn installs(line: &str) -> bool {
    line.split("&&")
        .flat_map(|part| part.split(';'))
        .all(|command| {
            INSTALLS
                .iter()
                .any(|install| command.trim().starts_with(install))
        })
}

/// The commands `job` runs on every branch or for every pull request, apart from those that
/// install a tool, in order.
fn ci_commands(workflow: &str, job: &str) -> Vec<Command> {
    let mut commands = Vec::new();
    let variables = env(workflow, job);
    for step in steps(workflow, job) {
        if on_main_only(&step) {
            continue;
        }
        let fresh_home = step.run.iter().any(|line| line == FRESH_HOME);
        let dir = step.working_directory.clone().unwrap_or_default();
        for line in &step.run {
            if line == FRESH_HOME || installs(line) {
                continue;
            }
            commands.push((
                job.to_owned(),
                dir.clone(),
                fresh_home,
                variables.clone(),
                line.clone(),
            ));
        }
    }
    commands
}

/// The commands the gate's steps hold for `job`, in the order they run.
fn gate_commands(job: &str) -> Vec<Command> {
    STEPS
        .iter()
        .filter(|step| step.job == job)
        .map(|step| {
            (
                step.job.to_owned(),
                step.dir.to_owned(),
                step.fresh_home,
                step.env
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
                step.command.to_owned(),
            )
        })
        .collect()
}

#[test]
fn each_command_that_ci_runs_on_every_branch_is_a_step_of_the_quality_gate() {
    let workflow = workflow();
    for job in JOBS {
        let ci = ci_commands(&workflow, job);
        assert!(!ci.is_empty(), "the job `{job}` runs no command");
        let gate = gate_commands(job);
        for command in &ci {
            assert!(gate.contains(command), "the gate lacks {command:?}");
        }
    }
}

#[test]
fn each_step_of_the_quality_gate_is_a_command_that_ci_runs_on_every_branch_or_pull_request() {
    let workflow = workflow();
    for step in STEPS {
        assert!(
            JOBS.contains(&step.job),
            "{} names the job {}",
            step.name,
            step.job
        );
    }
    for job in JOBS {
        let ci = ci_commands(&workflow, job);
        for command in gate_commands(job) {
            assert!(ci.contains(&command), "CI does not run {command:?}");
        }
    }
}

#[test]
fn a_command_that_ci_runs_only_on_main_is_not_a_step_of_the_quality_gate() {
    let main_only: Vec<String> = steps(&workflow(), "rust")
        .iter()
        .filter(|step| on_main_only(step))
        .flat_map(|step| step.run.clone())
        .collect();
    assert!(
        main_only.contains(&"cargo run -q -p loft-cli -- verify".to_owned()),
        "the reader finds the steps that run on main only: {main_only:?}"
    );
    for command in main_only {
        assert!(
            STEPS.iter().all(|step| step.command != command),
            "the gate runs `{command}`"
        );
    }
}

#[test]
fn a_command_that_ci_runs_only_for_a_pull_request_is_a_step_of_the_quality_gate() {
    let pull_request_only: Vec<String> = steps(&workflow(), "rust")
        .iter()
        .filter(|step| {
            step.condition
                .as_deref()
                .is_some_and(|condition| condition == PULL_REQUEST)
        })
        .flat_map(|step| step.run.clone())
        .collect();
    assert!(
        pull_request_only.contains(&"cargo run -q -p plant-branch-rules".to_owned()),
        "the reader finds the steps that run for a pull request only: {pull_request_only:?}"
    );
    for command in pull_request_only {
        assert!(
            STEPS.iter().any(|step| step.command == command),
            "the gate does not run `{command}`"
        );
    }
}

#[test]
fn the_steps_of_one_job_keep_that_job_s_order() {
    let workflow = workflow();
    for job in JOBS {
        assert_eq!(
            gate_commands(job),
            ci_commands(&workflow, job),
            "the job `{job}`"
        );
    }
}

/// A workflow whose job `rust` runs `steps`, each written as its lines.
fn rust_job(steps: &str) -> String {
    format!("jobs:\n  rust:\n    runs-on: ubuntu-latest\n    steps:\n{steps}")
}

#[test]
#[should_panic(expected = "github.ref != 'refs/heads/main'")]
fn a_condition_the_guard_does_not_know_fails_it_naming_the_condition() {
    let workflow =
        rust_job("      - if: github.ref != 'refs/heads/main'\n        run: cargo deny check\n");
    ci_commands(&workflow, "rust");
}

#[test]
fn an_install_that_runs_another_command_after_it_keeps_that_command_for_the_gate() {
    let workflow = rust_job("      - run: npm ci && npm run lint\n");
    let commands: Vec<String> = ci_commands(&workflow, "rust")
        .into_iter()
        .map(|(.., command)| command)
        .collect();
    assert_eq!(commands, ["npm ci && npm run lint"]);
}
