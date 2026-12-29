//! The git contract of the calls with which Yard Client learns whose commits brought a Yard Log to
//! a base branch: a merge commit's second parent, and the commits of a revision's first-parent
//! chain that another does not reach. A branch cut from another carries its Yard Log, and may be
//! merged first. Real git in a scratch repository and the Software Plant's git simulator must
//! answer them alike, byte for byte, and tell the store alike which Yard Logs came with another
//! branch than their own.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::{
    OURS, Scratch, dated, initialized, reply, root_file, root_text, simulated, unborn,
};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{CHAIN, SECOND_PARENT, VERIFY, YardGit};

/// When every commit is made, in seconds.
const AT: u64 = 1000;

/// The name of each Yard Log's own branch, below `feat/`, and whether its Yard Log came to `main`
/// with another branch.
const LOGS: [(&str, bool); 12] = [
    // The branch cut from it was merged first, and it went on.
    ("first", true),
    // The branch cut from it had taken in what came after the cut.
    ("synced", true),
    // It then took `main` in, and the branch cut from it with that.
    ("pulled", true),
    // It was then rebased onto `main`.
    ("rebased", true),
    // It holds nothing that the branch cut from it did not bring.
    ("whole", false),
    // It was merged after the branch cut from it.
    ("later", false),
    // It was merged after the branch cut from it, and went on.
    ("both", false),
    // It was merged itself, and went on.
    ("own", false),
    // It was merged itself, went on, was merged again and went on.
    ("again", false),
    // It was merged itself, moved onto `main` with that merge, and went on: its first-parent chain
    // is `main`'s from there on, as where another branch was merged and it was rebased.
    ("forwarded", true),
    // It was squashed into `main`, and went on.
    ("squashed", false),
    // It is deleted: nothing tells whose commits came.
    ("gone", false),
];

fn branch(name: &str) -> String {
    format!("feat/{name}")
}

fn root(name: &str) -> String {
    format!(".yard/feat/{name}/yardlog.yaml")
}

/// Commits `text` at `path` on the branch checked out.
fn commit(dir: &Scratch, repo: &Path, path: &str, text: &str) {
    dir.put(&format!("repo/{path}"), text);
    git(repo, &["add", "-A"]);
    dated(repo, AT, &["commit", "--quiet", "-m", path]);
}

/// Merges `branch` into `into` by a merge commit, or by `how` in its place.
fn merge(repo: &Path, into: &str, branch: &str, how: &str) {
    git(repo, &["switch", "--quiet", into]);
    dated(repo, AT, &["merge", "--quiet", how, branch]);
}

/// Opens the Yard Log `name` on a new branch of its own, cut from `main`.
fn opened(dir: &Scratch, repo: &Path, name: &str) {
    let branch = branch(name);
    git(repo, &["switch", "--quiet", "-c", &branch, "main"]);
    commit(dir, repo, &root(name), &root_text(OURS));
}

/// Commits `more` on the branch of the Yard Log `name`.
fn went_on(dir: &Scratch, repo: &Path, name: &str, more: &str) {
    git(repo, &["switch", "--quiet", &branch(name)]);
    commit(dir, repo, &format!("{name}.txt"), more);
}

/// Opens the Yard Log `name`, cuts another branch from its own, and merges that one into `main`.
fn cut_and_merged(dir: &Scratch, repo: &Path, name: &str) {
    opened(dir, repo, name);
    let next = branch(&format!("{name}-next"));
    git(repo, &["switch", "--quiet", "-c", &next]);
    commit(dir, repo, &format!("{name}-next.txt"), "next");
    merge(repo, "main", &next, "--no-ff");
}

/// A repository on `main` that holds each of [`LOGS`].
fn merged(dir: &Scratch) -> PathBuf {
    let repo = initialized(dir, "repo");
    commit(dir, &repo, "start.txt", "start");
    for name in ["first", "pulled", "rebased", "later", "both", "gone"] {
        cut_and_merged(dir, &repo, name);
        went_on(dir, &repo, name, "more");
    }
    cut_and_merged(dir, &repo, "whole");
    merge(&repo, &branch("pulled"), "main", "--no-ff");
    git(&repo, &["switch", "--quiet", &branch("rebased")]);
    dated(&repo, AT, &["rebase", "--quiet", "main"]);
    git(&repo, &["branch", "--quiet", "-D", &branch("gone")]);
    opened(dir, &repo, "synced");
    git(&repo, &["branch", "--quiet", &branch("synced-next")]);
    went_on(dir, &repo, "synced", "more");
    merge(&repo, &branch("synced-next"), &branch("synced"), "--no-ff");
    merge(&repo, "main", &branch("synced-next"), "--no-ff");
    went_on(dir, &repo, "synced", "and more");
    for name in ["own", "again", "forwarded"] {
        opened(dir, &repo, name);
    }
    for name in ["later", "both", "own", "again", "forwarded"] {
        merge(&repo, "main", &branch(name), "--no-ff");
    }
    merge(&repo, &branch("forwarded"), "main", "--ff-only");
    for name in ["both", "own", "again", "forwarded"] {
        went_on(dir, &repo, name, "yet more");
    }
    merge(&repo, "main", &branch("again"), "--no-ff");
    went_on(dir, &repo, "again", "still more");
    opened(dir, &repo, "squashed");
    merge(&repo, "main", &branch("squashed"), "--squash");
    dated(&repo, AT, &["commit", "--quiet", "-m", "squash"]);
    went_on(dir, &repo, "squashed", "more");
    git(&repo, &["switch", "--quiet", "main"]);
    repo
}

/// The words of each line git prints for `call` in `repo`.
fn lines(repo: &Path, call: &[&str]) -> Vec<Vec<String>> {
    let printed = String::from_utf8(git_output(repo, call).stdout).unwrap();
    printed
        .lines()
        .map(|line| line.split_whitespace().map(str::to_owned).collect())
        .collect()
}

/// Each commit of `repo` that a branch reaches, before its parents.
fn commits(repo: &Path) -> Vec<Vec<String>> {
    lines(repo, &["rev-list", "--all", "--parents"])
}

/// Each branch of `repo`, before the commit at its tip.
fn tips(repo: &Path) -> Vec<Vec<String>> {
    let format = "--format=%(refname:short) %(objectname)";
    lines(repo, &["for-each-ref", format, "refs/heads"])
}

/// The simulator's `merged`, given the commits and the tips of the repository real git made, and
/// the commit that brought each Yard Log to `main`.
fn scripted(repo: &Path) -> GitScenario {
    let mut scenario = GitScenario::clean_on("main").committed("tip", &[]);
    for commit in commits(repo) {
        let parents: Vec<&str> = commit[1..].iter().map(String::as_str).collect();
        scenario = scenario.descending(&commit[0], &parents);
    }
    for tip in tips(repo) {
        scenario = scenario.with_branch(&tip[0]).at_tip(&tip[0], &tip[1]);
    }
    let real = YardGit::from_command(real_git);
    for (name, _) in LOGS {
        let brought = real.reached(repo, "main", &root_file(&root(name), OURS));
        let commit = brought.unwrap().unwrap().commit;
        scenario = scenario.bringing("main", &root(name), OURS, (&commit, AT));
    }
    scenario
}

/// Asserts that real git in `dir` and the simulator, as `scenario` scripts it, answer each of
/// `calls` alike.
fn answer_alike(dir: &Path, scenario: &GitScenario, calls: &[Vec<String>]) {
    let plant = Scratch::new();
    let simulator = scenario.install(&plant.0);
    for call in calls {
        let real = real_git().arg("-C").arg(dir).args(call).output().unwrap();
        let simulated = simulator
            .apply(&mut Command::new("git"))
            .arg("-C")
            .arg(dir)
            .args(call)
            .output()
            .unwrap();
        assert_eq!(reply(&simulated), reply(&real), "git {call:?}");
    }
}

fn chain_call(other: &str, revision: &str) -> Vec<String> {
    let range = format!("{other}..{revision}");
    let call = CHAIN.into_iter().chain([range.as_str(), "--"]);
    call.map(str::to_owned).collect()
}

fn second_parent_call(commit: &str) -> Vec<String> {
    let second = [commit, SECOND_PARENT].concat();
    let call = VERIFY.into_iter().chain([second.as_str()]);
    call.map(str::to_owned).collect()
}

#[test]
fn the_simulator_answers_how_commits_descend_from_each_other_as_real_git_does() {
    let repository = Scratch::new();
    let dir = merged(&repository);
    let mut calls = vec![
        second_parent_call(&"0".repeat(40)),
        chain_call("missing", "main"),
        chain_call("main", "missing"),
    ];
    for commit in commits(&dir) {
        calls.push(second_parent_call(&commit[0]));
        calls.push(chain_call(&commit[0], "main"));
    }
    for (name, _) in LOGS {
        let own = format!("refs/heads/{}", branch(name));
        calls.push(chain_call("main", &own));
    }
    answer_alike(&dir, &scripted(&dir), &calls);
}

#[test]
fn before_the_first_commit_the_simulator_and_real_git_find_no_commit_to_start_from() {
    let repository = Scratch::new();
    let scenario = GitScenario::clean_on("main").orphan();
    let calls = [chain_call("main", "main"), second_parent_call("HEAD")];
    answer_alike(&unborn(&repository), &scenario, &calls);
}

#[test]
fn outside_a_repository_the_simulator_and_real_git_tell_nothing_of_how_commits_descend() {
    let calls = [chain_call("main", "main"), second_parent_call("HEAD")];
    answer_alike(
        &Scratch::new().0,
        &GitScenario::outside_repository(),
        &calls,
    );
}

#[test]
fn a_yard_log_came_with_another_branch_where_a_merge_of_one_brought_it_and_its_own_holds_more() {
    let repository = Scratch::new();
    let dir = merged(&repository);
    let plant = Scratch::new();
    for git in [
        YardGit::from_command(real_git),
        simulated(&scripted(&dir), &plant.0),
    ] {
        for (name, another) in LOGS {
            let root = root_file(&root(name), OURS);
            let came = git.came_with_another(&dir, "main", &branch(name), &root);
            assert_eq!(came.unwrap(), another, "{name}");
        }
    }
}
