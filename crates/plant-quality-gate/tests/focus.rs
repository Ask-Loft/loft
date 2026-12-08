//! A focused run reads the paths the branch changed since its merge base with the base branch,
//! and refuses to run when that merge base cannot be read.

use std::collections::BTreeSet;

use plant_quality_gate::changes::changed_paths;
use software_plant::GitScenario;

use crate::fixture::{BASE, Fixture, Scratch, passing, simulated, stderr};

/// The changed paths the gate reads through the git simulator scripted with `scenario`.
fn read(name: &str, scenario: &GitScenario) -> BTreeSet<String> {
    let scratch = Scratch::new(name);
    let git = simulated(scenario, scratch.path());
    changed_paths(&git, scratch.path(), "develop").unwrap()
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[test]
fn the_base_branch_is_develop_unless_base_names_another_revision() {
    let scenario = GitScenario::clean_on("feature").base("develop", BASE);
    let fixture = Fixture::new("base-default", &scenario, &passing());
    let default = fixture.run_at_top(&["--focused", "--dry-run"]);
    let other = fixture.run_at_top(&["--focused", "--base", "main", "--dry-run"]);
    assert_eq!(default.status.code(), Some(0), "{}", stderr(&default));
    assert_eq!(other.status.code(), Some(1));
    assert!(stderr(&other).contains("`main`"), "{}", stderr(&other));
}

#[test]
fn a_focused_run_gives_the_branch_check_s_step_its_base() {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", BASE)
        .base("develop-2.5", BASE);
    let fixture = Fixture::new("base-to-branch-rules", &scenario, &passing());
    let commands = |args: &[&str]| {
        let output = fixture.run_at_top(args);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        String::from_utf8(output.stdout).unwrap()
    };
    let branch_rules = |stdout: String| {
        stdout
            .lines()
            .find(|line| line.contains("plant-branch-rules"))
            .map(str::to_owned)
    };
    assert_eq!(
        branch_rules(commands(&[
            "--focused",
            "--base",
            "develop-2.5",
            "--dry-run"
        ])),
        Some("cargo run -q -p plant-branch-rules -- --base develop-2.5".to_owned())
    );
    assert_eq!(
        branch_rules(commands(&["--focused", "--dry-run"])),
        Some("cargo run -q -p plant-branch-rules -- --base develop".to_owned())
    );
    assert_eq!(
        branch_rules(commands(&["--dry-run"])),
        Some("cargo run -q -p plant-branch-rules".to_owned())
    );
}

#[test]
fn a_path_that_a_commit_since_the_merge_base_changed_added_or_removed_is_a_changed_path() {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", BASE)
        .changed_since(
            "develop",
            &["crates/yardlog/src/lib.rs", "docs/gone.md", "new.txt"],
        );
    assert_eq!(
        read("committed", &scenario),
        set(&["crates/yardlog/src/lib.rs", "docs/gone.md", "new.txt"])
    );
}

#[test]
fn a_path_that_the_working_tree_changes_and_no_commit_holds_yet_is_a_changed_path() {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", BASE)
        .with(" M", "crates/loftspec/src/lib.rs")
        .with("M ", "Cargo.toml");
    assert_eq!(
        read("working", &scenario),
        set(&["Cargo.toml", "crates/loftspec/src/lib.rs"])
    );
}

#[test]
fn a_new_file_that_git_does_not_ignore_is_a_changed_path() {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", BASE)
        .with("??", "changes/new-change.md")
        .with_ignored_file("target/debug/loft");
    assert_eq!(
        read("untracked", &scenario),
        set(&["changes/new-change.md"])
    );
}

#[test]
fn a_renamed_file_gives_both_its_old_path_and_its_new_path_as_changed_paths() {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", BASE)
        .renamed(
            "crates/yardlog/src/old.rs",
            "crates/yardlog-store/src/new.rs",
        );
    assert_eq!(
        read("renamed", &scenario),
        set(&[
            "crates/yardlog-store/src/new.rs",
            "crates/yardlog/src/old.rs"
        ])
    );
}

#[test]
fn outside_a_repository_the_quality_gate_exits_1_and_says_that_it_needs_a_repository() {
    let fixture = Fixture::new("outside", &GitScenario::outside_repository(), &passing());
    let output = fixture.run_at_top(&["--focused"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("needs a repository"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fixture.tools.calls(), Vec::new());
}

#[test]
fn a_base_that_names_no_commit_exits_1_and_names_the_base() {
    let fixture = Fixture::new(
        "unknown-base",
        &GitScenario::clean_on("feature"),
        &passing(),
    );
    let output = fixture.run_at_top(&["--focused", "--base", "nosuch"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("`nosuch` names no commit"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fixture.tools.calls(), Vec::new());
}

#[test]
fn a_base_with_no_common_ancestor_exits_1_and_names_the_base() {
    let scenario = GitScenario::clean_on("feature").unrelated("orphan");
    let fixture = Fixture::new("unrelated-base", &scenario, &passing());
    let output = fixture.run_at_top(&["--focused", "--base", "orphan"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("`orphan` shares no history"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fixture.tools.calls(), Vec::new());
}
