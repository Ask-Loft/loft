//! The branch check's binary, unchanged, run in a scratch directory with the git simulator as
//! the only `git` on its search path.

use std::process::{Command, Output};

use software_plant::GitScenario;

use crate::fixture::Scratch;

const CHANGELOG: &str = "# Changelog\n\n## 2.4.4 (2026-12-01)\n";
const MANIFEST: &str = "[package]\nname = \"loft-cli\"\nversion = \"2.4.4\"\n";

/// A branch that left `base` at `b0` with one commit, `c1`, that changes `files`.
fn branch(base: &str, files: &[&str]) -> GitScenario {
    GitScenario::clean_on("feature")
        .base(base, "b0")
        .committed_after("b0", "c1", "the one commit", files)
        .shown("b0", "CHANGELOG.md", CHANGELOG)
        .shown("HEAD", "CHANGELOG.md", CHANGELOG)
        .shown("HEAD", "crates/loft-cli/Cargo.toml", MANIFEST)
}

/// The check's run on `scenario` with `args`, and `GITHUB_BASE_REF` set to `pull_request`.
fn run(scenario: &GitScenario, args: &[&str], pull_request: Option<&str>) -> Output {
    let scratch = Scratch::new("binary");
    let installed = scenario.install(scratch.path());
    let mut command = Command::new(env!("CARGO_BIN_EXE_plant-branch-rules"));
    command.args(args).current_dir(scratch.path());
    match pull_request {
        Some(branch) => command.env("GITHUB_BASE_REF", branch),
        None => command.env_remove("GITHUB_BASE_REF"),
    };
    installed.apply(&mut command);
    command.output().unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn the_check_exits_1_while_it_reports_a_finding_and_0_when_it_reports_none() {
    let kept = run(&branch("develop", &["spec/a.yaml"]), &[], None);
    assert_eq!(kept.status.code(), Some(0), "{}", stderr(&kept));
    let broken = run(
        &branch("develop", &["spec/a.yaml", "crates/x/src/lib.rs"]),
        &[],
        None,
    );
    assert_eq!(broken.status.code(), Some(1));
    assert!(
        stderr(&broken).starts_with("c1 the one commit: changes `spec/` and"),
        "{}",
        stderr(&broken)
    );
}

#[test]
fn a_base_that_names_no_commit_or_shares_none_with_head_exits_1_and_names_it() {
    let scenario = branch("develop", &["spec/a.yaml"]).unrelated("orphan");
    for base in ["nosuch", "orphan"] {
        let refused = run(&scenario, &["--base", base], None);
        assert_eq!(refused.status.code(), Some(1), "{base}");
        assert!(
            stderr(&refused).contains(&format!("`{base}`")),
            "{}",
            stderr(&refused)
        );
    }
}

#[test]
fn in_a_pull_request_the_check_reads_against_the_branch_it_merges_into() {
    let scenario = branch("origin/develop-2.5", &["spec/a.yaml"]);
    let read = run(&scenario, &[], Some("develop-2.5"));
    assert_eq!(read.status.code(), Some(0), "{}", stderr(&read));
    let named = run(&scenario, &["--base", "origin/develop-2.5"], None);
    assert_eq!(named.status.code(), Some(0), "{}", stderr(&named));
}
