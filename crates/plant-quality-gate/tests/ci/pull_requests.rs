//! CI runs for a pull request into a branch that releases come from, `main`, `develop` or a minor
//! line `develop-X.Y`, and for no other: a pull request stacked on a feature branch is checked
//! once its change reaches a pull request into one of them.

use plant_quality_gate::ci::event;

use super::{patterns, takes, workflow};

/// The patterns of the branches a pull request of `workflow` merges into. Any other filter of the
/// event fails the guard, since it could leave out a pull request that the patterns take.
fn pull_request_patterns(workflow: &str) -> Vec<&str> {
    let pull_request = event(workflow, "pull_request").expect("a pull request starts the workflow");
    let [branches] = pull_request[..] else {
        panic!("the guard knows a pull request's `branches` alone: {pull_request:?}");
    };
    patterns("branches", branches)
}

/// Whether a pull request into the branch `name` starts CI.
fn pull_request_into_branch_runs(name: &str) -> bool {
    let workflow = workflow();
    pull_request_patterns(&workflow)
        .iter()
        .any(|pattern| takes(pattern, name))
}

#[test]
fn a_pull_request_into_main_or_develop_runs_ci() {
    for branch in ["main", "develop"] {
        assert!(pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_a_minor_line_runs_ci_whatever_the_digits_of_its_numbers() {
    for branch in [
        "develop-2.5",
        "develop-2.10",
        "develop-10.0",
        "develop-10.12",
    ] {
        assert!(pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_a_feature_branch_starts_no_run_of_ci() {
    for branch in [
        "ci-dedup-runs",
        "feat/yard",
        "feat/main",
        "main-2",
        "release/v3.0.0",
    ] {
        assert!(!pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
fn a_pull_request_into_a_branch_that_only_begins_as_a_minor_line_starts_no_run_of_ci() {
    for branch in [
        "develop-notes",
        "develop-2",
        "develop-2.",
        "develop-2.5-fix",
        "develop-2x5",
    ] {
        assert!(!pull_request_into_branch_runs(branch), "{branch}");
    }
}

#[test]
#[should_panic(expected = "the guard knows a pull request's `branches` alone")]
fn a_filter_of_a_pull_request_the_guard_does_not_know_fails_it() {
    pull_request_patterns("on:\n  pull_request:\n    branches: [main]\n    paths: [src]\n");
}
