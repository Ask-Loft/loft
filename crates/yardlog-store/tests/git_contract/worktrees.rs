//! The git contract of the repository's worktrees, which Yard Client lists to find the Yard Log of a
//! wave's parent: real git in a scratch repository and the simulator scripted alike must list
//! them alike, byte for byte, and the store must read real git's list; and each worktree's branch,
//! which both print alike from a directory of that worktree.

use std::path::{Path, PathBuf};
use std::process::Command;

use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{WORKTREE_LIST, YardGit};

use super::{committed, reply};
use crate::common::Scratch;

/// The call that prints the branch of the worktree it runs in.
const CURRENT_BRANCH: [&str; 4] = ["symbolic-ref", "--quiet", "--short", "HEAD"];

/// What real git answers to `call` from `dir`, and what the simulator scripted with `scenario`
/// answers, in that order.
fn answers(
    dir: &Path,
    scenario: &GitScenario,
    call: &[&str],
) -> [(Option<i32>, Vec<u8>, String); 2] {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    let real = real_git().arg("-C").arg(dir).args(call).output().unwrap();
    let simulated = (simulator.apply(&mut Command::new("git")))
        .arg("-C")
        .arg(dir)
        .args(call)
        .output()
        .unwrap();
    [reply(&real), reply(&simulated)]
}

/// The worktrees real git lists from `dir`, as the simulator scripted with `scenario` lists them,
/// byte for byte.
fn listed_alike(dir: &Path, scenario: &GitScenario) {
    let [real, simulated] = answers(dir, scenario, &WORKTREE_LIST);
    assert_eq!(simulated, real);
}

/// A repository on `main` in `repository`, with a linked worktree `wt` on `other` and one `loose`
/// on a detached HEAD: its main worktree, and the scenario that lists the three as git does, the
/// main worktree first, then the linked ones in the order of their paths.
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
fn the_simulator_prints_the_branch_of_the_worktree_a_call_runs_in_as_real_git_does() {
    let repository = Scratch::new();
    let (_, scenario) = linked(&repository);
    for (dir, branch) in [
        ("repo/sub/deep", Some("main")),
        ("wt", Some("other")),
        ("wt/sub", Some("other")),
        ("loose", None),
    ] {
        let dir = repository.0.join(dir);
        let [real, simulated] = answers(&dir, &scenario, &CURRENT_BRANCH);
        assert_eq!(simulated, real, "{}", dir.display());
        let stored = YardGit::from_command(real_git).branch(&dir).unwrap();
        assert_eq!(stored.as_deref(), branch, "{}", dir.display());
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
