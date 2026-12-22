//! A step whose tool is missing fails with the instruction that installs the tool, and the other
//! steps run; the gate installs nothing itself.

use software_plant::toolchain::ToolReply;
use software_plant::{GitScenario, ToolchainScenario};

use crate::fixture::{Fixture, passing, passing_without, stderr};

/// A gate run without `program`, after checking that it exited 1 and reported `failed`, the line
/// of the step that needs the program.
fn run_without(name: &str, program: &str, failed: &str) -> Fixture {
    let fixture = Fixture::new(
        name,
        &GitScenario::clean_on("feature"),
        &passing_without(program),
    );
    let output = fixture.run_at_top(&[]);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(text.contains(&format!("  {failed}\n")), "{text}");
    fixture
}

#[test]
fn without_deslop_please_the_architecture_step_fails_and_names_its_install_command() {
    let fixture = run_without(
        "no-deslop",
        "deslop-please",
        "architecture (`scripts/deslop.sh`): missing what it needs; run `scripts/deslop.sh install`",
    );
    assert_eq!(fixture.calls_of("deslop.sh"), Vec::<String>::new());
    assert!(fixture.calls_of("cargo").len() > 3, "the other steps ran");
}

#[test]
fn without_cargo_shear_the_dependencies_step_fails_and_names_its_install_command() {
    let fixture = run_without(
        "no-shear",
        "cargo-shear",
        "dependencies (`scripts/shear.sh`): missing what it needs; run `scripts/shear.sh install`",
    );
    assert_eq!(fixture.calls_of("shear.sh"), Vec::<String>::new());
    assert!(fixture.calls_of("cargo").len() > 3, "the other steps ran");
}

#[test]
fn without_rust_analyzer_the_unused_exports_step_fails_and_names_its_install_command() {
    let fixture = run_without(
        "no-analyzer",
        "rust-analyzer",
        "unused-exports (`cargo run -q -p plant-unused-exports`): missing what it needs; run `rustup component add rust-analyzer`",
    );
    let calls = fixture.calls_of("cargo");
    assert!(
        !calls
            .iter()
            .any(|call| call.contains("plant-unused-exports")),
        "{calls:?}"
    );
    assert!(calls.len() > 3, "the other steps ran");
}

#[test]
fn without_rust_analyzer_the_unused_exports_contract_step_fails_and_names_its_install_command() {
    let fixture = run_without(
        "no-analyzer-contract",
        "rust-analyzer",
        "unused-exports-contract (`cargo nextest run --workspace --profile unused-exports-contract --run-ignored only`): missing what it needs; run `rustup component add rust-analyzer`",
    );
    let calls = fixture.calls_of("cargo");
    assert!(
        !calls.iter().any(|call| call.contains("--run-ignored")),
        "{calls:?}"
    );
    assert!(calls.len() > 3, "the other steps ran");
}

#[test]
fn without_the_page_tests_packages_each_page_step_fails_and_names_npm_ci() {
    let fixture = Fixture::new("no-packages", &GitScenario::clean_on("feature"), &passing())
        .without_page_packages();
    let text = stderr(&fixture.run_at_top(&[]));
    for step in ["page-tests", "page-types"] {
        assert!(
            text.contains(&format!(
                "  {step} (`cd crates/loft-cli/yard-page-tests && "
            )) && text.contains("run `npm ci` in crates/loft-cli/yard-page-tests"),
            "{step}: {text}"
        );
    }
    assert_eq!(fixture.calls_of("npm"), Vec::<String>::new());
    assert_eq!(fixture.calls_of("claude").len(), 2, "the plugin steps ran");
}

#[test]
fn without_the_claude_program_each_plugin_step_fails_and_names_the_program() {
    let fixture = Fixture::new(
        "no-claude",
        &GitScenario::clean_on("feature"),
        &passing_without("claude"),
    );
    let text = stderr(&fixture.run_at_top(&[]));
    for step in ["plugin-validate", "plugin-test"] {
        assert!(
            text.lines()
                .any(|line| line.starts_with(&format!("  {step} ("))
                    && line.contains("`claude` program")),
            "{step}: {text}"
        );
    }
}

#[test]
fn the_quality_gate_installs_no_tool() {
    let tools = ToolchainScenario::default().answering("cargo", &[], ToolReply::exits(0));
    let fixture = Fixture::new(
        "installs-nothing",
        &GitScenario::clean_on("feature"),
        &tools,
    )
    .without_page_packages();
    fixture.run_at_top(&[]);
    let installs: Vec<String> = fixture
        .tools
        .calls()
        .into_iter()
        .map(|call| format!("{} {}", call.program, call.args.join(" ")))
        .filter(|call| call.contains("install") || call.starts_with("npm ci"))
        .collect();
    assert_eq!(installs, Vec::<String>::new());
}
