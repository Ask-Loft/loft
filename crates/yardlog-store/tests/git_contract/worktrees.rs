//! The git contract of the repository's worktrees, which Yard Client lists to find the Yard Log of a
//! wave's parent: real git in a scratch repository and the simulator scripted alike must list
//! them alike, byte for byte, and the store must read real git's list; and each worktree's branch,
//! which both print alike from a directory of that worktree.

use std::path::PathBuf;

use software_plant::GitScenario;
use software_plant::real_git::{git, real_git};
use yardlog_store::git::{WORKTREE_LIST, YardGit};

use super::{answered_alike, committed};
use crate::common::{Scratch, rev};

/// The call that prints the branch of the worktree it runs in.
const CURRENT_BRANCH: [&str; 4] = ["symbolic-ref", "--quiet", "--short", "HEAD"];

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
    let head = rev(&repo, "HEAD");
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
    answered_alike(&repo, &scenario, &[WORKTREE_LIST.to_vec()]);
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
        answered_alike(&dir, &scenario, &[CURRENT_BRANCH.to_vec()]);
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
    let scenario = GitScenario::clean_on("main");
    answered_alike(&repo, &scenario, &[WORKTREE_LIST.to_vec()]);
}

#[test]
fn a_scenario_that_lists_no_worktree_lists_the_one_the_call_runs_in_with_its_head_and_branch() {
    let repository = Scratch::new();
    let repo = committed(&repository);
    let scenario = GitScenario::clean_on("main").committed(&rev(&repo, "HEAD"), &[]);
    let list = [WORKTREE_LIST.to_vec()];
    answered_alike(&repo, &scenario, &list);
    let below = scenario.clone().below("sub/deep/");
    answered_alike(&repo.join("sub/deep"), &below, &list);
    git(&repo, &["checkout", "--quiet", "--detach"]);
    answered_alike(&repo, &scenario.detached(), &list);
}
