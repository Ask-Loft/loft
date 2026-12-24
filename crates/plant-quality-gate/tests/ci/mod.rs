//! The quality gate holds as its steps the commands that CI's jobs `rust`, `architecture`, `page`
//! and `plugin` run for a pull request, apart from those that install a tool; and CI runs once for
//! each change, for the events its workflow names.

use std::fs;

use plant_quality_gate::ci::{CiStep, env, event, jobs, outside_jobs, settings, steps};
use plant_quality_gate::steps::{JOBS, STEPS};

use crate::workspace::root;

mod pull_requests;

/// The line of a `run:` block that gives the plugin's steps a fresh home, as the gate's
/// `fresh_home` does.
const FRESH_HOME: &str = "export HOME=\"$(mktemp -d)\"";

/// The commands that install a tool, each with or without its arguments, which the gate leaves
/// to the developer.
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
            "the guard does not know for which runs a step with `if: {condition}` runs: \
             teach it, as it knows `{MAIN_ONLY}` and `{PULL_REQUEST}`"
        ),
    }
}

/// Whether `command` installs a tool: it is one of [`INSTALLS`], or one followed by its
/// arguments.
fn installs(command: &str) -> bool {
    INSTALLS.iter().any(|install| {
        command
            .strip_prefix(install)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// The commands of a `run:` line that the gate runs, those that install a tool left out: each
/// command that `&&` or `;` joins in it; a line joined by any other operator of the shell is kept
/// whole, which no step of the gate runs, so that the guard fails on it.
fn commands_of(line: &str) -> Vec<String> {
    if line.replace("&&", "").contains(['&', '|']) {
        return vec![line.to_owned()];
    }
    line.split("&&")
        .flat_map(|part| part.split(';'))
        .map(str::trim)
        .filter(|command| !command.is_empty() && !installs(command))
        .map(str::to_owned)
        .collect()
}

/// The settings a job may have of its own. None of them decides whether the job runs, as `if:`,
/// `needs:` and a quoted key that means one of them do.
const JOB_SETTINGS: [&str; 4] = ["runs-on", "env", "defaults", "steps"];

/// What keeps the guard from knowing that `job` is in every run of `workflow`: its first setting
/// that is none of [`JOB_SETTINGS`], or that the workflow has no such job.
fn unknown_setting(workflow: &str, job: &str) -> Option<String> {
    let settings = settings(workflow, job);
    if settings.is_empty() {
        return Some("no such job".to_owned());
    }
    settings
        .into_iter()
        .find(|line| {
            line.split_once(':')
                .is_none_or(|(key, _)| !JOB_SETTINGS.contains(&key))
        })
        .map(str::to_owned)
}

/// The commands `job` runs for a pull request, apart from those that install a tool, in order.
fn ci_commands(workflow: &str, job: &str) -> Vec<Command> {
    if let Some(setting) = unknown_setting(workflow, job) {
        panic!(
            "the job `{job}`: `{setting}`, which the guard does not know: the gate mirrors jobs \
             that run for every pull request"
        );
    }
    let mut commands = Vec::new();
    let variables = env(workflow, job);
    for step in steps(workflow, job) {
        if on_main_only(&step) {
            continue;
        }
        let fresh_home = step.run.iter().any(|line| line == FRESH_HOME);
        let dir = step.working_directory.clone().unwrap_or_default();
        for line in step.run.iter().filter(|line| *line != FRESH_HOME) {
            for command in commands_of(line) {
                commands.push((
                    job.to_owned(),
                    dir.clone(),
                    fresh_home,
                    variables.clone(),
                    command,
                ));
            }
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
fn each_command_that_ci_runs_for_a_pull_request_is_a_step_of_the_quality_gate() {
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
fn each_step_of_the_quality_gate_is_a_command_that_ci_runs_for_a_pull_request() {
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

/// The commands the guard takes from the job `rust` of a workflow whose steps are `steps`.
fn rust_commands(steps: &str) -> Vec<String> {
    ci_commands(&rust_job(steps), "rust")
        .into_iter()
        .map(|(.., command)| command)
        .collect()
}

#[test]
fn an_install_that_runs_another_command_after_it_keeps_that_command_for_the_gate() {
    assert_eq!(
        rust_commands("      - run: npm ci && npm run lint; cargo deny check\n"),
        ["npm run lint", "cargo deny check"]
    );
}

#[test]
fn a_line_that_joins_an_install_otherwise_than_by_and_or_a_semicolon_is_kept_whole() {
    for line in [
        "npm ci || npm run lint",
        "npm ci | tee install.log",
        "npm ci & npm run lint",
    ] {
        assert_eq!(rust_commands(&format!("      - run: {line}\n")), [line]);
    }
}

#[test]
fn a_command_that_only_begins_with_an_install_s_words_is_not_an_install() {
    assert_eq!(rust_commands("      - run: npm cit\n"), ["npm cit"]);
}

#[test]
#[should_panic(expected = "the job `rust`: `if: github.ref == 'refs/heads/main'`")]
fn a_condition_on_a_mirrored_job_fails_the_guard_naming_it() {
    let workflow = "jobs:\n  rust:\n    if: github.ref == 'refs/heads/main'\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test\n";
    ci_commands(workflow, "rust");
}

/// The patterns of the filter line `line`, which reads `key: [...]`.
fn patterns<'a>(key: &str, line: &'a str) -> Vec<&'a str> {
    line.strip_prefix(&format!("{key}: ["))
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| panic!("the guard reads `{key}: [...]`, not `{line}`"))
        .split(", ")
        .map(|pattern| pattern.trim_matches('"'))
        .collect()
}

/// The patterns of `workflow`'s push event, of its branches and of its tags. Any other filter of
/// the event fails the guard, since it could leave out a push that the patterns take.
fn push_patterns(workflow: &str) -> [Vec<&str>; 2] {
    let push = event(workflow, "push").expect("a push starts the workflow");
    let [branches, tags] = push[..] else {
        panic!("the guard knows a push's `branches` and `tags` alone: {push:?}");
    };
    [("branches", branches), ("tags", tags)].map(|(key, line)| patterns(key, line))
}

/// Whether GitHub's filter `pattern` takes the whole of `name`. It knows a `**` that ends the
/// pattern, any characters; `[0-9]+`, one digit or more; and a character that stands for itself.
/// Any other fails it.
fn takes(pattern: &str, name: &str) -> bool {
    if pattern == "**" {
        return true;
    }
    if let Some(rest) = pattern.strip_prefix("[0-9]+") {
        let digits = name.bytes().take_while(u8::is_ascii_digit).count();
        return (1..=digits).any(|end| takes(rest, &name[end..]));
    }
    let Some(first) = pattern.chars().next() else {
        return name.is_empty();
    };
    assert!(
        first.is_ascii_alphanumeric() || "-_./".contains(first),
        "the guard does not know `{first}` in the pattern `{pattern}`"
    );
    name.strip_prefix(first)
        .is_some_and(|rest| takes(&pattern[1..], rest))
}

/// Whether a push to the branch `name` starts CI.
fn push_to_branch_runs(name: &str) -> bool {
    let workflow = workflow();
    let [branches, _] = push_patterns(&workflow);
    branches.iter().any(|pattern| takes(pattern, name))
}

#[test]
fn no_job_of_ci_is_left_out_of_a_run_by_a_condition_of_its_own() {
    let workflow = workflow();
    let jobs = jobs(&workflow);
    assert!(JOBS.iter().all(|job| jobs.contains(job)), "{jobs:?}");
    for job in jobs {
        assert_eq!(unknown_setting(&workflow, job), None, "the job `{job}`");
    }
}

#[test]
fn a_job_that_may_be_left_out_of_a_run_is_found_however_its_condition_is_written() {
    for setting in [
        "    if: github.event_name == 'push'",
        "# A comment.\n    if: github.event_name == 'push'",
        "  # A comment.\n    if: github.event_name == 'push'",
        "    \"if\": github.event_name == 'push'",
        "    needs: architecture",
    ] {
        let workflow = format!("jobs:\n  rust:\n{setting}\n    runs-on: ubuntu-latest\n");
        let found = unknown_setting(&workflow, "rust");
        assert_eq!(found.as_deref(), setting.lines().last().map(str::trim));
    }
    let commented = "jobs:\n  rust: # Linux\n    if: github.event_name == 'push'\n";
    let [job] = jobs(commented)[..] else {
        panic!("the reader finds the one job: {:?}", jobs(commented));
    };
    assert!(unknown_setting(commented, job).is_some(), "{job}");
}

/// All of CI's workflow but its jobs. Another event or filter could run CI twice for a change or
/// leave one out, and another key, such as `concurrency:`, could cancel a run, so each is added
/// here with the criterion that asks for it.
const OUTSIDE_JOBS: [&str; 9] = [
    "name: CI",
    "on:",
    "  push:",
    "    branches: [main, develop, \"develop-[0-9]+.[0-9]+\"]",
    "    tags: [\"**\"]",
    "  pull_request:",
    "    branches: [main, develop, \"develop-[0-9]+.[0-9]+\"]",
    "  workflow_dispatch:",
    "jobs:",
];

#[test]
fn ci_starts_for_the_events_and_filters_the_guard_holds_and_no_other() {
    assert_eq!(outside_jobs(&workflow()), OUTSIDE_JOBS);
}

#[test]
fn another_event_or_filter_of_ci_is_not_what_the_guard_holds() {
    let workflow = workflow();
    for (from, to) in [
        ("+\"]\n    tags", "+\", \"topic/**\"]\n    tags"),
        ("+\"]\n    tags", "+\", \"hotfix/*\"]\n    tags"),
        (
            "+\"]\n  workflow_dispatch",
            "+\", \"feat/**\"]\n  workflow_dispatch",
        ),
        ("[\"**\"]", "[\"**\", \"!nightly\"]"),
        ("[\"**\"]", "[**]"),
        (
            "  workflow_dispatch:",
            "  workflow_dispatch:\n  pull_request_target:",
        ),
        ("  pull_request:", "  pull_request:\n    paths: [crates/**]"),
    ] {
        assert_eq!(workflow.matches(from).count(), 1, "{from}");
        let changed = workflow.replace(from, to);
        assert_ne!(outside_jobs(&changed), OUTSIDE_JOBS, "{to}");
    }
    for key in ["on: [push]", "concurrency:\n  group: ci"] {
        let changed = format!("{workflow}{key}\n");
        assert_ne!(outside_jobs(&changed), OUTSIDE_JOBS, "{key}");
    }
}

#[test]
fn a_push_to_main_or_develop_runs_ci() {
    for branch in ["main", "develop"] {
        assert!(push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_push_to_a_minor_line_runs_ci_whatever_the_digits_of_its_numbers() {
    for branch in [
        "develop-2.5",
        "develop-2.10",
        "develop-10.0",
        "develop-10.12",
    ] {
        assert!(push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_tag_runs_ci_whatever_its_name() {
    let workflow = workflow();
    let [_, tags] = push_patterns(&workflow);
    for tag in ["v3.0.0", "v3.0.0-alpha.1", "nightly", "team/build/7"] {
        assert!(tags.iter().any(|pattern| takes(pattern, tag)), "{tag}");
    }
}

#[test]
fn a_push_to_a_feature_branch_starts_no_run_of_ci() {
    for branch in [
        "ci-dedup-runs",
        "feat/yard",
        "feat/main",
        "main-2",
        "release/v3.0.0",
    ] {
        assert!(!push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_push_to_a_branch_that_only_begins_as_a_minor_line_starts_no_run_of_ci() {
    for branch in [
        "develop-notes",
        "develop-2",
        "develop-2.",
        "develop-2.5-fix",
        "develop-2x5",
    ] {
        assert!(!push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_person_can_start_ci_by_hand_with_no_input_to_give() {
    assert_eq!(event(&workflow(), "workflow_dispatch"), Some(vec![]));
}

#[test]
#[should_panic(expected = "the guard does not know `*` in the pattern `*`")]
fn a_pattern_the_guard_does_not_know_fails_it_naming_the_pattern() {
    takes("feat/*", "feat/yard");
}

#[test]
#[should_panic(expected = "the guard knows a push's `branches` and `tags` alone")]
fn a_filter_of_a_push_the_guard_does_not_know_fails_it() {
    push_patterns("on:\n  push:\n    branches: [main]\n    tags: [\"**\"]\n    paths: [src]\n");
}
