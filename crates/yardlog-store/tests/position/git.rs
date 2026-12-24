//! The git contract of where a branch stands: the commit its head names, where it left its base,
//! and the commits it holds that its base, as git last fetched it, lacks. Each scenario builds a
//! history with real git in a scratch repository and scripts the simulator with the commits real
//! git made, and the two must answer each call alike, byte for byte, and give the store the same
//! head, merge base and commits.

use std::path::{Path, PathBuf};
use std::process::Command;

use software_plant::GitScenario;
use software_plant::git::Made;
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

/// A history in `dir/repo` whose base `main` was fetched past the local branch: `main` holds
/// `start`, `origin/main`, which `main` tracks, holds `fetched` past it, `feature` holds `work` past
/// `fetched` and is checked out, and `alone`, a local branch that tracks none, holds `start`.
fn fetched_history(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/README.md", "start\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "start"]);
    git(
        &repo,
        &["remote", "add", "origin", "https://forge.example/shelf.git"],
    );
    git(
        &repo,
        &["commit", "--quiet", "--allow-empty", "-m", "fetched"],
    );
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        &repo,
        &["branch", "--quiet", "--set-upstream-to=origin/main", "main"],
    );
    git(&repo, &["switch", "--quiet", "-c", "feature"]);
    git(&repo, &["commit", "--quiet", "--allow-empty", "-m", "work"]);
    git(&repo, &["branch", "--quiet", "--force", "main", "HEAD~2"]);
    git(&repo, &["branch", "--quiet", "alone", "HEAD~2"]);
    repo
}

/// The simulator's scenario for the history real git made in `repo` by [`fetched_history`].
fn fetched_scripted(repo: &Path) -> GitScenario {
    let made = |revision: &str, subject: &str| Made {
        commit: rev(repo, revision),
        author: "Plant".to_owned(),
        email: "plant@example.com".to_owned(),
        at: 1_700_000_000,
        subject: subject.to_owned(),
        changed: Vec::new(),
    };
    GitScenario::clean_on("feature")
        .made(made("HEAD~2", "start"))
        .made(made("HEAD~1", "fetched"))
        .made(made("HEAD", "work"))
        .with_config("remote.origin.url", "https://forge.example/shelf.git")
        .tracking("main", "origin/main")
        .with_branch("alone")
        .base("refs/remotes/origin/main", &rev(repo, "origin/main"))
        .base("refs/heads/main", &rev(repo, "main"))
        .base("refs/heads/alone", &rev(repo, "alone"))
}

/// The commits, by their ids, that the branch holds and each of `main`, `alone` and a branch that
/// does not exist lacks, as git last fetched it.
fn ahead(git: &YardGit, dir: &Path) -> [Option<Vec<String>>; 3] {
    let hashes = |base| {
        (git.ahead_of(dir, base).unwrap())
            .map(|commits| commits.into_iter().map(|commit| commit.hash).collect())
    };
    [hashes("main"), hashes("alone"), hashes("nope")]
}

#[test]
fn the_store_learns_the_same_commits_a_base_as_last_fetched_lacks_from_the_simulator_and_real_git()
{
    let repository = Scratch::new();
    let repo = fetched_history(&repository);
    let plant = Scratch::new();
    let real = ahead(&YardGit::from_command(real_git), &repo);
    let simulated = ahead(&simulated(&fetched_scripted(&repo), &plant.0), &repo);
    assert_eq!(simulated, real);
    let [main, alone, nope] = real;
    // `main` tracks `origin/main`, so the base is read from what was last fetched of it.
    assert_eq!(main, Some(vec![rev(&repo, "HEAD")]));
    assert_eq!(alone, Some(vec![rev(&repo, "HEAD~1"), rev(&repo, "HEAD")]));
    assert_eq!(nope, None);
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
