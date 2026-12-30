//! CI runs once for each change, for the events its workflow names: a push to a branch that
//! releases come from, `main`, `develop` or a minor line `develop-X.Y`, a pull request into one of
//! them, every tag, and a start by hand. A push to a feature branch, and a pull request stacked on
//! one, start no run.

use plant_quality_gate::ci::{event, outside_jobs};

use super::workflow;

/// The branches that releases come from, apart from the minor lines.
const RELEASE_BRANCHES: [&str; 2] = ["main", "develop"];

/// Minor lines `develop-X.Y`, with one digit and with two in each of their numbers.
const MINOR_LINES: [&str; 4] = [
    "develop-2.5",
    "develop-2.10",
    "develop-10.0",
    "develop-10.12",
];

/// Feature branches, with a slash in their names and without, and some that hold a release
/// branch's name.
const FEATURE_BRANCHES: [&str; 5] = [
    "ci-dedup-runs",
    "feat/yard",
    "feat/main",
    "main-2",
    "release/v3.0.0",
];

/// Branches whose names begin as a minor line's do and name none.
const NEAR_MINOR_LINES: [&str; 5] = [
    "develop-notes",
    "develop-2",
    "develop-2.",
    "develop-2.5-fix",
    "develop-2x5",
];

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

/// The patterns of the branches a pull request of `workflow` merges into. Any other filter of the
/// event fails the guard, since it could leave out a pull request that the patterns take.
fn pull_request_patterns(workflow: &str) -> Vec<&str> {
    let pull_request = event(workflow, "pull_request").expect("a pull request starts the workflow");
    let [branches] = pull_request[..] else {
        panic!("the guard knows a pull request's `branches` alone: {pull_request:?}");
    };
    patterns("branches", branches)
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

/// Whether a pull request into the branch `name` starts CI.
fn pull_request_into_branch_runs(name: &str) -> bool {
    let workflow = workflow();
    pull_request_patterns(&workflow)
        .iter()
        .any(|pattern| takes(pattern, name))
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
    for branch in RELEASE_BRANCHES {
        assert!(push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_push_to_a_minor_line_runs_ci_whatever_the_digits_of_its_numbers() {
    for branch in MINOR_LINES {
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
    for branch in FEATURE_BRANCHES {
        assert!(!push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_push_to_a_branch_that_only_begins_as_a_minor_line_starts_no_run_of_ci() {
    for branch in NEAR_MINOR_LINES {
        assert!(!push_to_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_main_or_develop_runs_ci() {
    for branch in RELEASE_BRANCHES {
        assert!(pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_a_minor_line_runs_ci_whatever_the_digits_of_its_numbers() {
    for branch in MINOR_LINES {
        assert!(pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_a_feature_branch_starts_no_run_of_ci() {
    for branch in FEATURE_BRANCHES {
        assert!(!pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_a_branch_that_only_begins_as_a_minor_line_starts_no_run_of_ci() {
    for branch in NEAR_MINOR_LINES {
        assert!(!pull_request_into_branch_runs(branch), "{branch}");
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

#[test]
#[should_panic(expected = "the guard knows a pull request's `branches` alone")]
fn a_filter_of_a_pull_request_the_guard_does_not_know_fails_it() {
    pull_request_patterns("on:\n  pull_request:\n    branches: [main]\n    paths: [src]\n");
}
