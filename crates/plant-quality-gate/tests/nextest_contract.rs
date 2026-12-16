//! What the quality gate relies on from real `cargo nextest`, checked on demand, since each test
//! lists every test of the workspace and so builds them all:
//! `cargo nextest run -p plant-quality-gate --run-ignored only -E 'test(/nextest_contract/)'`.

use std::process::Command;

use serde_json::Value;

use crate::workspace::root;

/// What `cargo nextest list` gives for the workspace with `args`.
fn listing(args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO"))
        .args(["nextest", "list", "--workspace", "--message-format", "json"])
        .args(args)
        .current_dir(root())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Whether `listing` selects a test of the package `name`.
fn selects(listing: &Value, name: &str) -> bool {
    listing["rust-suites"]
        .as_object()
        .unwrap()
        .values()
        .filter(|suite| suite["package-name"] == name)
        .flat_map(|suite| suite["testcases"].as_object().unwrap().values())
        .any(|case| case["filter-match"]["status"] == "matches")
}

#[test]
#[ignore = "lists every test of the workspace; run on demand"]
fn rdeps_of_a_crate_selects_the_crates_that_depend_on_it_through_a_dev_dependency() {
    let listing = listing(&["-E", "rdeps(software-plant)"]);
    for name in ["loft-ports", "loftspec-store", "yardlog-store", "loft-cli"] {
        assert!(selects(&listing, name), "{name}");
    }
    assert!(!selects(&listing, "yardlog"));
}

#[test]
#[ignore = "lists every test of the workspace; run on demand"]
fn cargo_nextest_run_with_a_group_s_profile_runs_its_tests_without_the_gate() {
    let in_process = listing(&["--profile", "in-process"]);
    let process = listing(&["--profile", "process"]);
    for name in ["loftspec", "yardlog", "loft-common"] {
        assert!(
            selects(&in_process, name) && !selects(&process, name),
            "{name}"
        );
    }
    for name in ["loft-cli", "loftspec-store", "plant-quality-gate"] {
        assert!(
            selects(&process, name) && !selects(&in_process, name),
            "{name}"
        );
    }
}

#[test]
#[ignore = "builds every test of the workspace; run on demand"]
fn a_run_whose_profile_and_filter_select_no_test_passes_with_no_tests_pass() {
    let run = |extra: &[&str]| {
        Command::new(env!("CARGO"))
            .args(["nextest", "run", "--workspace", "--profile", "in-process"])
            .args(["-E", "package(loft-cli)"])
            .args(extra)
            .current_dir(root())
            .output()
            .unwrap()
    };
    let failing = run(&[]);
    assert_eq!(failing.status.code(), Some(4), "{failing:?}");
    assert!(
        String::from_utf8_lossy(&failing.stderr).contains("no tests to run"),
        "{failing:?}"
    );
    let passing = run(&["--no-tests=pass"]);
    assert!(passing.status.success(), "{passing:?}");
}
