//! The git contract of the call with which a publish learns when an Assembly's Yard Log reached
//! the publish branch: the commits of the branch's first-parent chain that added a path, a merge
//! adding what its first parent lacked. Real git in a scratch repository and the Software Plant's
//! git simulator must answer it alike, byte for byte, and give the store the same times.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::{Scratch, simulated};
use software_plant::GitScenario;
use software_plant::real_git::{git, real_git, setup_git};
use yardlog::Time;
use yardlog_store::git::{ADDED, YardGit};

/// A Yard Log merged into `main` from its branch, then removed and added again on `main`.
const MERGED: &str = ".yard/feat/x/yardlog.yaml";
/// A Yard Log committed on `main` itself.
const DIRECT: &str = ".yard/direct/yardlog.yaml";
/// A Yard Log merged into `main` after `MERGED`.
const LATER: &str = ".yard/feat/y/yardlog.yaml";
/// A path no commit added.
const NEVER: &str = ".yard/never/yardlog.yaml";

const PATHS: [&str; 4] = [MERGED, DIRECT, LATER, NEVER];

/// Runs git in `repo` with every date at `at` seconds.
fn dated(repo: &Path, at: u64, args: &[&str]) {
    let date = format!("@{at} +0000");
    let output = setup_git()
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// Commits everything the worktree holds at `at` seconds.
fn commit(repo: &Path, at: u64, subject: &str) {
    git(repo, &["add", "-A"]);
    dated(repo, at, &["commit", "--quiet", "-m", subject]);
}

/// A repository on `main`: `DIRECT` committed at 1500; `MERGED` committed on `feat/x` at 2000 and
/// merged at 3000, removed at 3500 and added again at 3600; `LATER` committed on `feat/y` at 3700
/// and merged at 4000.
fn merged(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/a.txt", "a\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    commit(&repo, 1000, "start");
    dir.put(&format!("repo/{DIRECT}"), "root\n");
    commit(&repo, 1500, "direct");
    git(&repo, &["switch", "--quiet", "-c", "feat/x"]);
    dir.put(&format!("repo/{MERGED}"), "root\n");
    commit(&repo, 2000, "x");
    git(&repo, &["switch", "--quiet", "main"]);
    dir.put("repo/b.txt", "b\n");
    commit(&repo, 2500, "other");
    dated(
        &repo,
        3000,
        &["merge", "--quiet", "--no-ff", "-m", "merge x", "feat/x"],
    );
    std::fs::remove_file(repo.join(MERGED)).unwrap();
    commit(&repo, 3500, "remove x");
    dir.put(&format!("repo/{MERGED}"), "root again\n");
    commit(&repo, 3600, "x again");
    git(&repo, &["switch", "--quiet", "-c", "feat/y"]);
    dir.put(&format!("repo/{LATER}"), "root\n");
    commit(&repo, 3700, "y");
    git(&repo, &["switch", "--quiet", "main"]);
    dated(
        &repo,
        4000,
        &["merge", "--quiet", "--no-ff", "-m", "merge y", "feat/y"],
    );
    repo
}

/// The simulator's `merged`.
fn scripted() -> GitScenario {
    GitScenario::clean_on("main")
        .committed("tip", &[])
        .adding(MERGED, &[3600, 3000])
        .adding(DIRECT, &[1500])
        .adding(LATER, &[4000])
}

/// A repository on `main` with no commit yet.
fn unborn(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    repo
}

/// One scenario: how real git builds it, and the same scenario for the simulator.
type Case = (&'static str, fn(&Scratch) -> PathBuf, fn() -> GitScenario);

const CASES: [Case; 2] = [
    ("merged and committed", merged, scripted),
    ("no commit yet", unborn, || {
        GitScenario::clean_on("main").orphan()
    }),
];

/// What one call printed and how it exited; the error message only where git exits 128.
fn reply(output: &Output) -> (Option<i32>, Vec<u8>, String) {
    let code = output.status.code();
    let stderr = if code == Some(128) {
        String::from_utf8_lossy(&output.stderr).into_owned()
    } else {
        String::new()
    };
    (code, output.stdout.clone(), stderr)
}

#[test]
fn the_simulator_answers_which_commits_added_a_path_as_real_git_does() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario().install(&plant.0);
        for path in PATHS {
            let call: Vec<&str> = ADDED.into_iter().chain(["--", path]).collect();
            let real = real_git().arg("-C").arg(&dir).args(&call).output().unwrap();
            let simulated = simulator
                .apply(&mut Command::new("git"))
                .arg("-C")
                .arg(&dir)
                .args(&call)
                .output()
                .unwrap();
            assert_eq!(reply(&simulated), reply(&real), "{name}: git {call:?}");
        }
    }
}

fn learned(git: &YardGit, dir: &Path) -> Vec<Option<Time>> {
    PATHS
        .iter()
        .map(|path| git.reached(dir, path).unwrap())
        .collect()
}

#[test]
fn the_store_learns_the_same_times_from_the_simulator_and_real_git() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        assert_eq!(
            learned(&simulated(&scenario(), &plant.0), &dir),
            learned(&YardGit::from_command(real_git), &dir),
            "{name}"
        );
    }
}

#[test]
fn a_path_reached_the_branch_with_the_oldest_commit_of_its_first_parent_chain_that_added_it() {
    let repository = Scratch::new();
    let dir = merged(&repository);
    let git = YardGit::from_command(real_git);
    let at = |seconds| Some(Time::from_unix_seconds(seconds).unwrap());
    assert_eq!(learned(&git, &dir), [at(3000), at(1500), at(4000), None]);
    assert_eq!(git.reached(&unborn(&repository), MERGED).unwrap(), None);
}
