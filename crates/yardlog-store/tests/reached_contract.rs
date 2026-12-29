//! The git contract of the call with which Yard Client learns when a path reached a branch: the
//! commits of the branch's first-parent chain that added it, a merge adding what its first parent
//! lacked, each with its id and committer time. A publish asks it of the branch checked out, to
//! order the Assemblies its labels go to; a command asks it of an Assembly's base branch, to learn
//! the merge that brought the Assembly's Yard Log there. Real git in a scratch repository and the
//! Software Plant's git simulator must answer it alike, byte for byte, and give the store the same
//! commits.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::{Scratch, simulated};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git, setup_git};
use yardlog::Time;
use yardlog_store::git::{ADDED, Arrival, YardGit};

/// A Yard Log merged into `main` from its branch, then removed and added again on `main`.
const MERGED: &str = ".yard/feat/x/yardlog.yaml";
/// A Yard Log committed on `main` itself.
const DIRECT: &str = ".yard/direct/yardlog.yaml";
/// A Yard Log merged into `main` after `MERGED`.
const LATER: &str = ".yard/feat/y/yardlog.yaml";
/// A Yard Log that `main` took over unchanged from its branch, moving its tip onto the branch's.
const FORWARDED: &str = ".yard/feat/f/yardlog.yaml";
/// A Yard Log squashed into one commit of `main`.
const SQUASHED: &str = ".yard/feat/s/yardlog.yaml";
/// A path no commit added.
const NEVER: &str = ".yard/never/yardlog.yaml";

const PATHS: [&str; 6] = [MERGED, DIRECT, LATER, FORWARDED, SQUASHED, NEVER];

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

/// A repository on `main`: `FORWARDED` committed on `feat/f` at 1200, which `main` took over at
/// once; `DIRECT` committed at 1500; `MERGED` committed on `feat/x` at 2000 and merged at 3000,
/// removed at 3500 and added again at 3600; `LATER` committed on `feat/y` at 3700 and merged at
/// 4000; `SQUASHED` committed on `feat/s` at 4200 and squashed into `main` at 4500. The
/// remote-tracking branch `origin/start` stands at the first commit, before any of them.
fn merged(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/a.txt", "a\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    commit(&repo, 1000, "start");
    git(&repo, &["update-ref", "refs/remotes/origin/start", "HEAD"]);
    git(&repo, &["switch", "--quiet", "-c", "feat/f"]);
    dir.put(&format!("repo/{FORWARDED}"), "root\n");
    commit(&repo, 1200, "f");
    git(&repo, &["switch", "--quiet", "main"]);
    git(&repo, &["merge", "--quiet", "--ff-only", "feat/f"]);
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
    git(&repo, &["switch", "--quiet", "-c", "feat/s"]);
    dir.put(&format!("repo/{SQUASHED}"), "root\n");
    commit(&repo, 4200, "s");
    git(&repo, &["switch", "--quiet", "main"]);
    git(&repo, &["merge", "--quiet", "--squash", "feat/s"]);
    commit(&repo, 4500, "squash s");
    repo
}

/// The repository of [`merged`] whose tip is signed, with the settings by which git's log would
/// follow a Yard Log to another it is a copy of, leave a merge out of what adds a path, and print
/// what checks a signature among its lines: here git's own usage, which it prints when it is run
/// as the checker.
fn configured(dir: &Scratch) -> PathBuf {
    let repo = merged(dir);
    let tip = git_output(&repo, &["cat-file", "commit", "HEAD"]).stdout;
    let tip = String::from_utf8(tip).unwrap();
    let (headers, message) = tip.split_once("\n\n").unwrap();
    let signature = "-----BEGIN PGP SIGNATURE-----\n \n c2ln\n -----END PGP SIGNATURE-----";
    let signed = format!("{headers}\ngpgsig {signature}\n\n{message}");
    dir.put("signed", &signed);
    let object = dir.0.join("signed").display().to_string();
    let written = git_output(&repo, &["hash-object", "-t", "commit", "-w", &object]).stdout;
    let written = String::from_utf8(written).unwrap();
    git(&repo, &["update-ref", "refs/heads/main", written.trim()]);
    for (name, value) in [
        ("log.follow", "true"),
        ("log.diffMerges", "off"),
        ("log.showSignature", "true"),
        ("gpg.program", "git"),
    ] {
        git(&repo, &["config", name, value]);
    }
    repo
}

/// The id of each commit of `repo`, by its subject.
fn ids(repo: &Path) -> BTreeMap<String, String> {
    let call = ["log", "--all", "--no-show-signature", "--format=%s%x09%H"];
    let output = git_output(repo, &call);
    let printed = String::from_utf8(output.stdout).unwrap();
    printed
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(subject, id)| (subject.to_owned(), id.to_owned()))
        .collect()
}

/// The simulator's `merged`, naming each commit by the id real git gave it. No setting changes
/// what the call prints, so it is the simulator's `configured` too.
fn scripted(repo: &Path) -> GitScenario {
    let ids = ids(repo);
    let by = |subject: &str, at: u64| (ids[subject].clone(), at);
    GitScenario::clean_on("main")
        .committed("tip", &[])
        .tracking("main", "origin/start")
        .adding("main", FORWARDED, &[by("f", 1200)])
        .adding("main", DIRECT, &[by("direct", 1500)])
        .adding("main", MERGED, &[by("x again", 3600), by("merge x", 3000)])
        .adding("main", LATER, &[by("merge y", 4000)])
        .adding("main", SQUASHED, &[by("squash s", 4500)])
        .adding("feat/y", FORWARDED, &[by("f", 1200)])
        .adding("feat/y", DIRECT, &[by("direct", 1500)])
        .adding(
            "feat/y",
            MERGED,
            &[by("x again", 3600), by("merge x", 3000)],
        )
        .adding("feat/y", LATER, &[by("y", 3700)])
}

/// A repository on `main` with no commit yet.
fn unborn(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    repo
}

/// One scenario: how real git builds it, the same scenario for the simulator, made from the
/// repository real git built, and the revisions asked of it.
type Case = (
    &'static str,
    fn(&Scratch) -> PathBuf,
    fn(&Path) -> GitScenario,
    &'static [&'static str],
);

const CASES: [Case; 3] = [
    (
        "merged and committed",
        merged,
        scripted,
        &["HEAD", "main", "feat/y", "origin/start", "gone"],
    ),
    (
        "settings that change git's log",
        configured,
        scripted,
        &["HEAD", "main", "feat/y"],
    ),
    (
        "no commit yet",
        unborn,
        |_| GitScenario::clean_on("main").orphan(),
        &["HEAD", "main"],
    ),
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
fn the_simulator_answers_which_commits_of_a_revision_added_a_path_as_real_git_does() {
    for (name, build, scenario, revisions) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario(&dir).install(&plant.0);
        for revision in revisions {
            for path in PATHS {
                let call: Vec<&str> = ADDED.into_iter().chain([*revision, "--", path]).collect();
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
}

fn learned(git: &YardGit, dir: &Path, revisions: &[&str]) -> Vec<Option<Arrival>> {
    let asked = revisions.iter().flat_map(|revision| {
        PATHS
            .iter()
            .map(move |path| git.reached(dir, revision, path).unwrap())
    });
    asked.collect()
}

#[test]
fn the_store_learns_the_same_commits_from_the_simulator_and_real_git() {
    for (name, build, scenario, revisions) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        assert_eq!(
            learned(&simulated(&scenario(&dir), &plant.0), &dir, revisions),
            learned(&YardGit::from_command(real_git), &dir, revisions),
            "{name}"
        );
    }
}

/// The commit of `repo` with `subject`, made at `seconds`, as the store learns it.
fn made(repo: &Path, subject: &str, seconds: u64) -> Arrival {
    Arrival {
        commit: ids(repo)[subject].clone(),
        at: Time::from_unix_seconds(seconds).unwrap(),
    }
}

/// With which commit each of [`PATHS`] reached `main` in the repository `repo` of [`merged`].
fn on_main(repo: &Path) -> Vec<Option<Arrival>> {
    let added = [
        ("merge x", 3000),
        ("direct", 1500),
        ("merge y", 4000),
        // The base branch took over the branch's own commit: no merge commit holds its time.
        ("f", 1200),
        ("squash s", 4500),
    ];
    let arrivals = added.map(|(subject, at)| Some(made(repo, subject, at)));
    arrivals.into_iter().chain([None]).collect()
}

#[test]
fn a_path_reached_the_branch_with_the_oldest_commit_of_its_first_parent_chain_that_added_it() {
    let repository = Scratch::new();
    let dir = merged(&repository);
    let git = YardGit::from_command(real_git);
    assert_eq!(learned(&git, &dir, &["main"]), on_main(&dir));
    assert_eq!(learned(&git, &dir, &["HEAD"]), on_main(&dir));
    let later = git.reached(&dir, "feat/y", LATER).unwrap();
    assert_eq!(later, Some(made(&dir, "y", 3700)));
    let unborn = unborn(&repository);
    assert_eq!(git.reached(&unborn, "HEAD", MERGED).unwrap(), None);
}

#[test]
fn no_setting_of_git_s_log_changes_the_commit_a_path_reached_the_branch_with_or_its_time() {
    let repository = Scratch::new();
    let dir = configured(&repository);
    let git = YardGit::from_command(real_git);
    assert_eq!(learned(&git, &dir, &["main"]), on_main(&dir));
}
