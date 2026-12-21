//! `--dry-run` prints the command of each step and runs none; an argument that is not valid runs
//! no step and is named.

use software_plant::GitScenario;

use crate::fixture::{Fixture, passing};

#[test]
fn a_dry_run_prints_each_command_on_standard_output_one_for_each_line_in_order() {
    let fixture = Fixture::new("dry-lines", &GitScenario::clean_on("feature"), &passing());
    let output = fixture.run_at_top(&["--dry-run"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines,
        [
            "cargo fmt --all -- --check",
            "cargo run -q -p plant-branch-rules",
            "cargo clippy --workspace --all-targets -- -D warnings",
            "cargo run -q -p plant-unused-exports",
            "scripts/deslop.sh",
            "scripts/shear.sh",
            "cargo nextest run --workspace",
            "cargo nextest run --workspace --profile unused-exports-contract --run-ignored only",
            "cargo doc --workspace --no-deps --document-private-items",
            "python3 -m unittest discover -s scripts/agent-review",
            "cargo run -q -p loft-cli -- fmt --check",
            "cargo run -q -p loft-cli -- check --fail-on warning",
            "cargo run -q -p loft-cli -- reconcile --fail-on warning",
            "cd crates/loft-cli/yard-page-tests && npm test",
            "cd crates/loft-cli/yard-page-tests && npm run types",
            "claude plugin validate plugins/claude/loft",
            "claude plugin test plugins/claude/loft",
        ]
    );
}

#[test]
fn a_dry_run_runs_no_step_and_exits_0() {
    let fixture = Fixture::new("dry-none", &GitScenario::clean_on("feature"), &passing());
    let output = fixture.run_at_top(&["--dry-run"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(fixture.tools.calls(), Vec::new());
}

#[test]
fn an_unknown_option_exits_2_and_names_the_argument_on_standard_error() {
    let fixture = Fixture::new("unknown", &GitScenario::clean_on("feature"), &passing());
    let output = fixture.run_at_top(&["--frobnicate"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("--frobnicate"), "{stderr}");
}

#[test]
fn no_step_runs_after_a_usage_error() {
    let fixture = Fixture::new("usage", &GitScenario::clean_on("feature"), &passing());
    fixture.run_at_top(&["--frobnicate"]);
    assert_eq!(fixture.tools.calls(), Vec::new());
}

#[test]
fn an_option_without_its_value_exits_2_and_names_the_argument_on_standard_error() {
    let fixture = Fixture::new("no-value", &GitScenario::clean_on("feature"), &passing());
    let output = fixture.run_at_top(&["--focused", "--base"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("--base"), "{stderr}");
}
