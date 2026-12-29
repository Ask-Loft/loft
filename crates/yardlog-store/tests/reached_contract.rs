//! The git contract of the call with which Yard Client learns when a Yard Log reached a branch: the
//! latest commit of the branch's first-parent chain that brought the Yard Log's key into its root,
//! a merge bringing what its first parent lacked, with its id and committer time. A publish asks it
//! of the branch checked out, to order the Assemblies its labels go to; a command asks it of an
//! Assembly's base branch, to learn the merge that brought the Assembly's Yard Log there. Real git
//! in a scratch repository and the Software Plant's git simulator must answer it alike, byte for
//! byte, and give the store the same commit.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::{OTHER, OURS, Scratch, root_file, root_text, sign_tip, simulated};
use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git, setup_git};
use yardlog::Time;
use yardlog_store::git::{Arrival, BROUGHT, YardGit};

/// A Yard Log merged into `main` from its branch, taken out again by a revert, and brought back.
const REDONE: &str = ".yard/feat/x/yardlog.yaml";
/// A Yard Log committed on `main` itself.
const DIRECT: &str = ".yard/direct/yardlog.yaml";
/// A Yard Log merged into `main` after `REDONE`.
const LATER: &str = ".yard/feat/y/yardlog.yaml";
/// A Yard Log that `main` took over unchanged from its branch, moving its tip onto the branch's.
const FORWARDED: &str = ".yard/feat/f/yardlog.yaml";
/// A Yard Log squashed into one commit of `main`.
const SQUASHED: &str = ".yard/feat/s/yardlog.yaml";
/// A Yard Log in the first commit of `main`.
const FIRST: &str = ".yard/first/yardlog.yaml";
/// A Yard Log merged into `main` in place of another that an earlier branch of its name left there.
const REUSED: &str = ".yard/feat/r/yardlog.yaml";
/// A Yard Log joined into another that `main` held, whose root lists it among those merged into it.
const JOINED: &str = ".yard/feat/j/yardlog.yaml";
/// A path no commit brought anything into.
const NEVER: &str = ".yard/never/yardlog.yaml";

const PATHS: [&str; 9] = [
    REDONE, DIRECT, LATER, FORWARDED, SQUASHED, FIRST, REUSED, JOINED, NEVER,
];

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

/// Commits `text` at `path` on a new branch `feat/<name>` at `at` seconds, with `name` as the
/// subject, and goes back to `main`.
fn on_branch(dir: &Scratch, repo: &Path, name: &str, (path, text): (&str, &str), at: u64) {
    git(repo, &["switch", "--quiet", "-c", &format!("feat/{name}")]);
    dir.put(&format!("repo/{path}"), text);
    commit(repo, at, name);
    git(repo, &["switch", "--quiet", "main"]);
}

/// Merges `feat/<name>` into `main` by a merge commit made at `at` seconds.
fn merge(repo: &Path, name: &str, at: u64) {
    let (subject, branch) = (format!("merge {name}"), format!("feat/{name}"));
    dated(
        repo,
        at,
        &["merge", "--quiet", "--no-ff", "-m", &subject, &branch],
    );
}

/// A repository on `main`: `FIRST` committed at 1000, with another Yard Log where `REUSED` and
/// `JOINED` come later; `FORWARDED` committed on `feat/f` at 1200, which `main` took over at once;
/// `DIRECT` committed at 1500; `REDONE` committed on `feat/x` at 2000 and merged at 3000, taken out
/// at 3500 and brought back at 3600; `LATER` committed on `feat/y` at 3700 and merged at 4000;
/// `SQUASHED` committed on `feat/s` at 4200 and squashed into `main` at 4500; `REUSED` committed on
/// `feat/r` at 4600 and merged at 4700; and `JOINED` committed on `feat/j` at 4800 and merged at
/// 4900. The remote-tracking branch `origin/start` stands at the first commit.
fn merged(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    let (ours, other) = (root_text(OURS), root_text(OTHER));
    dir.put(&format!("repo/{FIRST}"), &ours);
    dir.put(&format!("repo/{REUSED}"), &other);
    dir.put(&format!("repo/{JOINED}"), &other);
    git_init(&repo);
    commit(&repo, 1000, "start");
    git(&repo, &["update-ref", "refs/remotes/origin/start", "HEAD"]);
    on_branch(dir, &repo, "f", (FORWARDED, &ours), 1200);
    git(&repo, &["merge", "--quiet", "--ff-only", "feat/f"]);
    dir.put(&format!("repo/{DIRECT}"), &ours);
    commit(&repo, 1500, "direct");
    on_branch(dir, &repo, "x", (REDONE, &ours), 2000);
    dir.put("repo/b.txt", "b\n");
    commit(&repo, 2500, "other");
    merge(&repo, "x", 3000);
    std::fs::remove_file(repo.join(REDONE)).unwrap();
    commit(&repo, 3500, "revert x");
    dir.put(&format!("repo/{REDONE}"), &ours);
    commit(&repo, 3600, "x again");
    on_branch(dir, &repo, "y", (LATER, &ours), 3700);
    merge(&repo, "y", 4000);
    on_branch(dir, &repo, "s", (SQUASHED, &ours), 4200);
    git(&repo, &["merge", "--quiet", "--squash", "feat/s"]);
    commit(&repo, 4500, "squash s");
    on_branch(dir, &repo, "r", (REUSED, &ours), 4600);
    merge(&repo, "r", 4700);
    let joined = format!("{other}merged:\n  - {OURS}\n");
    on_branch(dir, &repo, "j", (JOINED, &joined), 4800);
    merge(&repo, "j", 4900);
    repo
}

/// Makes `repo` a repository on `main` with no commit yet.
fn git_init(repo: &Path) {
    std::fs::create_dir_all(repo).unwrap();
    git(repo, &["init", "--quiet", "-b", "main"]);
}

/// The repository of [`merged`] whose tip is signed, with the settings by which git's log would
/// follow a Yard Log to another it is a copy of, leave a merge or the first commit out of what
/// brings a text, and print what checks a signature among its lines.
fn configured(dir: &Scratch) -> PathBuf {
    let repo = merged(dir);
    sign_tip(dir, &repo);
    for (name, value) in [
        ("log.follow", "true"),
        ("log.diffMerges", "off"),
        ("log.showRoot", "false"),
        ("grep.patternType", "extended"),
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

/// The subject and the time of the commit that brought the Yard Log at each path to `main`.
const ON_MAIN: [(&str, &str, u64); 8] = [
    (REDONE, "x again", 3600),
    (DIRECT, "direct", 1500),
    (LATER, "merge y", 4000),
    // The base branch took over the branch's own commit: no merge commit holds its time.
    (FORWARDED, "f", 1200),
    (SQUASHED, "squash s", 4500),
    (FIRST, "start", 1000),
    (REUSED, "merge r", 4700),
    (JOINED, "merge j", 4900),
];

/// The same for `feat/y`, cut from `main` before `LATER` and what came after it.
const ON_LATER: [(&str, &str, u64); 5] = [
    (REDONE, "x again", 3600),
    (DIRECT, "direct", 1500),
    (LATER, "y", 3700),
    (FORWARDED, "f", 1200),
    (FIRST, "start", 1000),
];

/// The simulator's `merged`, naming each commit by the id real git gave it. No setting changes
/// what the call prints, so it is the simulator's `configured` too.
fn scripted(repo: &Path) -> GitScenario {
    let ids = ids(repo);
    let on = |branch: &'static str, brought: &'static [(&str, &str, u64)]| {
        (brought.iter()).map(move |(path, subject, at)| (branch, *path, *subject, *at))
    };
    let first = on("origin/start", &[(FIRST, "start", 1000)]);
    on("main", &ON_MAIN)
        .chain(on("feat/y", &ON_LATER))
        .chain(first)
        .fold(
            GitScenario::clean_on("main")
                .committed("tip", &[])
                .tracking("main", "origin/start"),
            |scenario, (branch, path, subject, at)| {
                scenario.bringing(branch, path, OURS, (ids[subject].as_str(), at))
            },
        )
}

/// A repository on `main` with no commit yet.
fn unborn(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("unborn");
    git_init(&repo);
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
fn the_simulator_answers_which_commit_of_a_revision_brought_a_text_as_real_git_does() {
    let searched = format!("-S{OURS}");
    for (name, build, scenario, revisions) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario(&dir).install(&plant.0);
        for revision in revisions {
            for path in PATHS {
                let path = format!(":/{path}");
                let call: Vec<&str> = BROUGHT
                    .into_iter()
                    .chain([searched.as_str(), *revision, "--", path.as_str()])
                    .collect();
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
            .map(move |path| git.reached(dir, revision, &root_file(path, OURS)).unwrap())
    });
    asked.collect()
}

#[test]
fn the_store_learns_the_same_commit_from_the_simulator_and_real_git() {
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

/// The commit with which the Yard Log at each of [`PATHS`] reached a branch of the repository
/// `repo`, where `brought` gives it one.
fn arrivals(repo: &Path, brought: &[(&str, &str, u64)]) -> Vec<Option<Arrival>> {
    let ids = ids(repo);
    let arrival = |path: &&str| {
        let (_, subject, at) = brought.iter().find(|(brought, ..)| brought == path)?;
        Some(Arrival {
            commit: ids[*subject].clone(),
            at: Time::from_unix_seconds(*at).unwrap(),
        })
    };
    PATHS.iter().map(arrival).collect()
}

#[test]
fn a_yard_log_reached_the_branch_with_the_latest_commit_of_its_first_parent_chain_that_brought_it()
{
    let repository = Scratch::new();
    let dir = merged(&repository);
    let git = YardGit::from_command(real_git);
    assert_eq!(learned(&git, &dir, &["main"]), arrivals(&dir, &ON_MAIN));
    assert_eq!(learned(&git, &dir, &["HEAD"]), arrivals(&dir, &ON_MAIN));
    assert_eq!(learned(&git, &dir, &["feat/y"]), arrivals(&dir, &ON_LATER));
    let below = dir.join(".yard/feat");
    assert_eq!(learned(&git, &below, &["main"]), arrivals(&dir, &ON_MAIN));
    let unborn = unborn(&repository);
    let asked = root_file(REDONE, OURS);
    assert_eq!(git.reached(&unborn, "HEAD", &asked).unwrap(), None);
}

#[test]
fn a_branch_holds_a_yard_log_by_its_key_in_place_of_another_and_joined_into_another() {
    let repository = Scratch::new();
    let dir = configured(&repository);
    let git = YardGit::from_command(real_git);
    let holds = |revision, path, key| (git.holds(&dir, revision, &root_file(path, key))).unwrap();
    for (path, other) in [(REUSED, false), (JOINED, true)] {
        assert!(holds("main", path, OURS), "{path}");
        assert_eq!(holds("main", path, OTHER), other, "{path}");
        assert!(!holds("origin/start", path, OURS), "{path}");
        assert!(holds("origin/start", path, OTHER), "{path}");
    }
}

#[test]
fn no_setting_of_git_s_log_changes_the_commit_a_yard_log_reached_the_branch_with_or_its_time() {
    let repository = Scratch::new();
    let dir = configured(&repository);
    let git = YardGit::from_command(real_git);
    assert_eq!(learned(&git, &dir, &["main"]), arrivals(&dir, &ON_MAIN));
}
