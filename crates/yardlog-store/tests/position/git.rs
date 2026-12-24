//! The git contract of where a branch stands: the commit its head names and where it left its
//! base. Each scenario builds a history with real git in a scratch repository and scripts the
//! simulator with the commits real git made, and the two must answer each call alike, byte for
//! byte, and give the store the same head and merge base.

use std::path::{Path, PathBuf};
use std::process::Command;

use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{HEAD_COMMIT, MERGE_BASE, YardGit};

use crate::common::{Scratch, simulated};
use crate::git_contract::reply;

/// The full id of the commit `revision` names in `dir`, as real git gives it.
fn rev(dir: &Path, revision: &str) -> String {
    let output = git_output(dir, &["rev-parse", revision]);
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

/// A history in `dir/repo`: a commit on `main`, `feature` left it with one more and is checked
/// out, and `lonely` shares no history with either.
fn history(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/README.md", "start\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "start"]);
    git(&repo, &["switch", "--quiet", "--orphan", "lonely"]);
    git(
        &repo,
        &["commit", "--quiet", "--allow-empty", "-m", "alone"],
    );
    git(&repo, &["switch", "--quiet", "-c", "feature", "main"]);
    git(
        &repo,
        &["commit", "--quiet", "--allow-empty", "-m", "feature"],
    );
    repo
}

/// The simulator's scenario for the history real git made in `repo`.
fn scripted(repo: &Path) -> GitScenario {
    GitScenario::clean_on("feature")
        .committed(&rev(repo, "HEAD"), &[])
        .base("refs/heads/main", &rev(repo, "main"))
        .unrelated("refs/heads/lonely")
}

/// Each call the store makes to learn where the branch stands.
fn calls() -> Vec<Vec<&'static str>> {
    let merge_base = |base: &'static str| MERGE_BASE.iter().copied().chain([base]).collect();
    vec![
        HEAD_COMMIT.to_vec(),
        merge_base("refs/heads/main"),
        merge_base("refs/heads/lonely"),
        merge_base("refs/heads/nope"),
    ]
}

#[test]
fn the_simulator_answers_the_calls_for_where_a_branch_stands_as_real_git_does() {
    let repository = Scratch::new();
    let repo = history(&repository);
    let plant = Scratch::new();
    let simulator = scripted(&repo).install(&plant.0);
    for call in calls() {
        let real = real_git()
            .arg("-C")
            .arg(&repo)
            .args(&call)
            .output()
            .unwrap();
        let simulated = simulator
            .apply(&mut Command::new("git"))
            .arg("-C")
            .arg(&repo)
            .args(&call)
            .output()
            .unwrap();
        assert_eq!(reply(&simulated), reply(&real), "git {call:?}");
    }
}

/// What the store learns of where the branch stands: its head, and where it left `main`,
/// `lonely` and a branch that does not exist.
fn learned(git: &YardGit, dir: &Path) -> (Option<String>, [Option<String>; 3]) {
    let base = |name| git.merge_base(dir, name).unwrap();
    (
        git.head(dir).unwrap(),
        [base("main"), base("lonely"), base("nope")],
    )
}

#[test]
fn the_store_learns_the_same_head_and_merge_base_from_the_simulator_and_real_git() {
    let repository = Scratch::new();
    let repo = history(&repository);
    let plant = Scratch::new();
    let real = learned(&YardGit::from_command(real_git), &repo);
    assert_eq!(learned(&simulated(&scripted(&repo), &plant.0), &repo), real);
    let (head, [main, lonely, nope]) = real;
    assert_eq!(head.as_deref().map(str::len), Some(40), "a full commit id");
    assert_eq!(main, Some(rev(&repo, "main")));
    assert_eq!((lonely, nope), (None, None));
}

#[test]
fn a_branch_with_no_commit_yet_has_no_head() {
    let repository = Scratch::new();
    let repo = repository.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    let plant = Scratch::new();
    let simulator = simulated(&GitScenario::clean_on("main"), &plant.0);
    assert_eq!(YardGit::from_command(real_git).head(&repo).unwrap(), None);
    assert_eq!(simulator.head(&repo).unwrap(), None);
}

#[test]
fn the_merge_base_is_taken_against_the_local_branch_never_a_remote_tracking_one() {
    let repository = Scratch::new();
    let repo = history(&repository);
    // A remote-tracking `origin/main` exists, and no local `origin/main`.
    git(&repo, &["update-ref", "refs/remotes/origin/main", "main"]);
    let real = YardGit::from_command(real_git);
    assert_eq!(real.merge_base(&repo, "origin/main").unwrap(), None);
    assert_eq!(
        real.merge_base(&repo, "main").unwrap(),
        Some(rev(&repo, "main"))
    );
}
