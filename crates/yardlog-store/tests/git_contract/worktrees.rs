//! The git contract of the repository's worktrees, which Yard Client lists to find the Yard Log of a
//! wave's parent: real git in a scratch repository and the simulator scripted alike must list
//! them alike, byte for byte, and the store must read real git's list.

use software_plant::GitScenario;
use software_plant::real_git::{git, real_git};
use yardlog_store::git::{WORKTREE_LIST, YardGit};

use super::{answered_alike, committed};
use crate::common::{Scratch, rev};

#[test]
fn the_simulator_lists_the_worktrees_and_their_branches_as_real_git_does() {
    let repository = Scratch::new();
    let repo = committed(&repository);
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
    // git lists the main worktree first, then the linked ones in the order of their paths.
    let scenario = GitScenario::clean_on("main")
        .with_worktree(&path("repo"), &head, Some("main"))
        .with_worktree(&path("loose"), &head, None)
        .with_worktree(&path("wt"), &head, Some("other"));
    answered_alike(&repo, &scenario, &[WORKTREE_LIST.to_vec()]);
    let listed = YardGit::from_command(real_git).worktrees(&repo).unwrap();
    let branches: Vec<Option<&str>> = listed.iter().map(|w| w.branch.as_deref()).collect();
    assert_eq!(branches, [Some("main"), None, Some("other")]);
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
