//! A focused run reads the paths the branch changed since its merge base with the base branch,
//! and refuses to run when that merge base cannot be read.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{self, Command};

use loft_ports::git::Git;
use plant_quality_gate::changes::changed_paths;
use software_plant::{GitScenario, git_executable};

use crate::fixture::{Fixture, passing};

const BASE: &str = "1f2e3d4c5b6a79881f2e3d4c5b6a79881f2e3d4c";

/// The changed paths the gate reads through the git simulator scripted with `scenario`.
fn read(name: &str, scenario: &GitScenario) -> BTreeSet<String> {
    let dir = env::temp_dir().join(format!("plant-quality-gate-focus-{name}-{}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let installed = scenario.install(&dir);
    let git = Git::from_command(move || {
        let mut command = Command::new(git_executable());
        installed.apply(&mut command);
        command
    });
    let root: PathBuf = dir.canonicalize().unwrap();
    changed_paths(&git, &root, "develop").unwrap()
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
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
