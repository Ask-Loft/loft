//! The quality gate runs each of its steps from the repository's top directory, runs every step
//! whether an earlier one failed or not, and reports each step that failed.

use software_plant::GitScenario;
use software_plant::toolchain::ToolReply;

use crate::fixture::{Fixture, PAGE_TESTS, passing};

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn the_steps_run_from_the_top_directory_whatever_directory_the_gate_was_run_from() {
    let fixture = Fixture::new(
        "top",
        &GitScenario::clean_on("feature").below("sub/dir/"),
        &passing(),
    );
    let output = fixture.run(&[], &fixture.root.join("sub/dir"));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    for call in fixture.tools.calls() {
        let expected = if call.program == "npm" {
            fixture.root.join(PAGE_TESTS)
        } else {
            fixture.root.clone()
        };
        assert_eq!(call.dir, expected, "{call:?}");
    }
}

#[test]
fn a_step_runs_after_an_earlier_step_failed() {
    let tools = passing().answering("cargo", &["fmt"], ToolReply::exits(1));
    let fixture = Fixture::new("after", &GitScenario::clean_on("feature"), &tools);
    fixture.run_at_top(&[]);
    let cargo = fixture.calls_of("cargo");
    assert_eq!(cargo[0], "fmt --all -- --check");
    assert!(cargo.len() > 1, "later steps ran: {cargo:?}");
    assert_eq!(fixture.calls_of("npm"), ["test", "run types"]);
}

#[test]
fn the_command_of_each_step_is_written_to_standard_error_before_the_step_runs() {
    let tools = passing().answering(
        "cargo",
        &["clippy"],
        ToolReply::exits(0).stderr("CLIPPY RAN\n"),
    );
    let fixture = Fixture::new("announce", &GitScenario::clean_on("feature"), &tools);
    let text = stderr(&fixture.run_at_top(&[]));
    let announced = text
        .find("==> cargo clippy --workspace --all-targets -- -D warnings")
        .expect("the step is announced");
    let ran = text.find("CLIPPY RAN").expect("the step ran");
    assert!(announced < ran, "{text}");
    for command in [
        "cargo fmt --all -- --check",
        "scripts/deslop.sh",
        "cargo nextest run --workspace",
    ] {
        assert!(
            text.contains(&format!("==> {command}\n")),
            "{command} in {text}"
        );
    }
}

#[test]
fn after_the_last_step_each_failed_step_is_listed_with_its_exit_status() {
    let tools = passing()
        .answering("cargo", &["fmt"], ToolReply::exits(1))
        .answering("cargo", &["clippy"], ToolReply::exits(101));
    let fixture = Fixture::new("listed", &GitScenario::clean_on("feature"), &tools);
    let text = stderr(&fixture.run_at_top(&[]));
    let last = text
        .find("==> claude plugin test plugins/claude/loft")
        .expect("the last step is announced");
    let report = &text[last..];
    assert!(report.contains("2 of 11 steps failed"), "{report}");
    assert!(
        report.contains("  fmt (`cargo fmt --all -- --check`): exit status 1\n"),
        "{report}"
    );
    assert!(
        report.contains(
            "  clippy (`cargo clippy --workspace --all-targets -- -D warnings`): exit status 101\n"
        ),
        "{report}"
    );
}

#[test]
fn the_gate_exits_0_when_every_step_passed_and_1_when_a_step_failed() {
    let passed = Fixture::new("passed", &GitScenario::clean_on("feature"), &passing());
    let failing = passing().answering("npm", &["run", "types"], ToolReply::exits(2));
    let failed = Fixture::new("failed", &GitScenario::clean_on("feature"), &failing);
    assert_eq!(
        (
            passed.run_at_top(&[]).status.code(),
            failed.run_at_top(&[]).status.code()
        ),
        (Some(0), Some(1))
    );
}

#[test]
fn without_options_the_test_step_runs_every_test_of_the_workspace() {
    let fixture = Fixture::new("workspace", &GitScenario::clean_on("feature"), &passing());
    fixture.run_at_top(&[]);
    let nextest: Vec<String> = fixture
        .calls_of("cargo")
        .into_iter()
        .filter(|call| call.starts_with("nextest"))
        .collect();
    assert_eq!(nextest, ["nextest run --workspace"]);
}
