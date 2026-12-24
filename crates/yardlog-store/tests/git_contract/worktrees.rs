//! The git contract of the repository's worktrees, which Yard Client lists to find the Yard Log of a
//! wave's parent: real git in a scratch repository and the simulator scripted alike must list
//! them alike, byte for byte, and the store must read real git's list.

use std::path::{Path, PathBuf};
use std::process::Command;

use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{WORKTREE_LIST, YardGit};

use super::{committed, reply};
use crate::common::Scratch;

/// The worktrees real git lists from `dir`, as the simulator scripted with `scenario` lists them,
/// byte for byte.
fn listed_alike(dir: &Path, scenario: &GitScenario) {
    alike(dir, scenario, &WORKTREE_LIST);
}

/// Holds the simulator scripted with `scenario` to what real git answers to `call` in `dir`, byte
/// for byte.
fn alike(dir: &Path, scenario: &GitScenario, call: &[&str]) {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    let real = real_git().arg("-C").arg(dir).args(call).output().unwrap();
    let simulated_reply = simulator
        .apply(&mut Command::new("git"))
        .arg("-C")
        .arg(dir)
        .args(call)
        .output()
        .unwrap();
    assert_eq!(reply(&simulated_reply), reply(&real));
}

/// A repository on `main` in `repository`, with a worktree on `other` and one on a detached HEAD
/// beside it, and the scenario that scripts all three.
fn linked(repository: &Scratch) -> (PathBuf, GitScenario) {
    let repo = committed(repository);
    git(
        &repo,
        &["worktree", "add", "--quiet", "-b", "other", "../wt"],
    );
    git(
        &repo,
        &["worktree", "add", "--quiet", "--detach", "../loose"],
    );
    let output = git_output(&repo, &["rev-parse", "HEAD"]);
    let head = String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned();
    let path = |dir: &str| {
        let resolved = repository.0.join(dir).canonicalize().unwrap();
        resolved.display().to_string()
    };
    // git lists the main worktree first, then the linked ones in the order of their paths.
    let scenario = GitScenario::clean_on("main")
        .with_worktree(&path("repo"), &head, Some("main"))
        .with_worktree(&path("loose"), &head, None)
        .with_worktree(&path("wt"), &head, Some("other"));
    (repo, scenario)
}

#[test]
fn the_simulator_lists_the_worktrees_and_their_branches_as_real_git_does() {
    let repository = Scratch::new();
    let (repo, scenario) = linked(&repository);
    listed_alike(&repo, &scenario);
    let listed = YardGit::from_command(real_git).worktrees(&repo).unwrap();
    let branches: Vec<Option<&str>> = listed.iter().map(|w| w.branch.as_deref()).collect();
    assert_eq!(branches, [Some("main"), None, Some("other")]);
}

#[test]
fn the_simulator_gives_each_worktree_the_branch_it_is_on_as_real_git_does() {
    let repository = Scratch::new();
    let (_, scenario) = linked(&repository);
    for worktree in ["repo", "loose", "wt"] {
        alike(
            &repository.0.join(worktree),
            &scenario,
            &["symbolic-ref", "--quiet", "--short", "HEAD"],
        );
    }
}

#[test]
fn a_repository_with_no_commit_yet_lists_its_one_worktree() {
    let repository = Scratch::new();
    let repo = repository.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    listed_alike(&repo, &GitScenario::clean_on("main"));
}
