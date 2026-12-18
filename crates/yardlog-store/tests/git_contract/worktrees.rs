//! The git contract of the repository's worktrees, which Yard Client lists to find the Yard Log of a
//! wave's parent: real git in a scratch repository and the simulator scripted alike must list
//! them alike, byte for byte, and give the store the same worktrees and branches.

use std::path::Path;
use std::process::Command;

use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{WORKTREE_LIST, YardGit};

use super::{committed, reply};
use crate::common::{Scratch, simulated};

/// The worktrees real git lists from `dir`, as the simulator scripted with `scenario` lists them:
/// the reply to the call, and what the store learns of it.
fn listed_alike(dir: &Path, scenario: &GitScenario) {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    let real = real_git()
        .arg("-C")
        .arg(dir)
        .args(WORKTREE_LIST)
        .output()
        .unwrap();
    let simulated_reply = simulator
        .apply(&mut Command::new("git"))
        .arg("-C")
        .arg(dir)
        .args(WORKTREE_LIST)
        .output()
        .unwrap();
    assert_eq!(reply(&simulated_reply), reply(&real));
    assert_eq!(
        simulated(scenario, &plant.0).worktrees(dir).unwrap(),
        YardGit::from_command(real_git).worktrees(dir).unwrap()
    );
}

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
    listed_alike(&repo, &scenario);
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
    listed_alike(&repo, &GitScenario::clean_on("main"));
}
