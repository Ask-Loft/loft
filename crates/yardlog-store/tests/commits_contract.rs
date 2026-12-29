//! The git contract of the calls a cycle of an Assembly makes as it ends: the commit checked out,
//! and the commits made since the cycle started, each with the lines it changed. Real git in a
//! scratch repository and the Software Plant's git simulator must answer them alike, byte for
//! byte, and give the store the same commits.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::{Scratch, sign_tip, simulated};
use software_plant::GitScenario;
use software_plant::git::{Changed, Made};
use software_plant::real_git::{git, real_git, setup_git};
use yardlog::record::assembly::Commit;
use yardlog_store::git::{COMMITS, HEAD_COMMIT, YardGit};

/// The commits `committed` makes: each one's id, time and subject, oldest first.
const MADE: [(&str, u64, &str); 4] = [
    (
        "ac1c2da112304a5c16ca9ffd4aabfac39d4eb415",
        1_700_000_000,
        "start",
    ),
    (
        "7d572fcf9d1aacbed119c5c89f423f054a6f2f72",
        1_700_000_100,
        "Add two",
    ),
    (
        "9b4fdbf1f3ae39a5dd9ea1c6e2807d34cde654eb",
        1_700_000_200,
        "A binary",
    ),
    (
        "c33b1bc705577e80ce98d7cbaa477a2b24346ae6",
        1_700_000_300,
        "Nothing",
    ),
];

/// A commit id that names no commit of the repository.
const UNKNOWN: &str = "0123456789012345678901234567890123456789";

/// Commits what the worktree holds at `at` seconds, as `Plant`, with `subject`.
fn commit(repo: &Path, at: u64, subject: &str) {
    let date = format!("@{at} +0000");
    let output = setup_git()
        .arg("-C")
        .arg(repo)
        .args(["commit", "--quiet", "--allow-empty", "-m", subject])
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

/// A repository on `main` with the four commits of `MADE`: a file, then a changed file and a new
/// one whose path holds a space, then a binary file, then nothing.
fn committed(dir: &Scratch) -> PathBuf {
    let repo = dir.0.join("repo");
    dir.put("repo/a.txt", "a\n");
    git(&repo, &["init", "--quiet", "-b", "main"]);
    git(&repo, &["add", "."]);
    commit(&repo, MADE[0].1, MADE[0].2);
    dir.put("repo/a.txt", "a\nb\n");
    dir.put("repo/d/b c.txt", "x\ny\n");
    git(&repo, &["add", "."]);
    commit(&repo, MADE[1].1, MADE[1].2);
    dir.put("repo/bin", "\u{0}\u{1}");
    git(&repo, &["add", "."]);
    commit(&repo, MADE[2].1, MADE[2].2);
    commit(&repo, MADE[3].1, MADE[3].2);
    repo
}

fn changed(path: &str, lines: Option<(u64, u64)>) -> Changed {
    Changed {
        path: path.to_owned(),
        added: lines.map(|(added, _)| added),
        removed: lines.map(|(_, removed)| removed),
    }
}

/// The simulator's `committed`.
fn scripted() -> GitScenario {
    let files = [
        vec![changed("a.txt", Some((1, 0)))],
        vec![
            changed("a.txt", Some((1, 0))),
            changed("d/b c.txt", Some((2, 0))),
        ],
        vec![changed("bin", None)],
        Vec::new(),
    ];
    MADE.iter().zip(files).fold(
        GitScenario::clean_on("main"),
        |scenario, ((id, at, subject), changed)| {
            scenario.made(Made {
                commit: (*id).to_owned(),
                author: "Plant".to_owned(),
                email: "plant@example.invalid".to_owned(),
                at: *at,
                subject: (*subject).to_owned(),
                changed,
            })
        },
    )
}

/// The repository of [`committed`] whose tip is signed, with the settings by which git's log would
/// print what checks a signature among its lines and leave out the files of the first commit.
fn configured(dir: &Scratch) -> PathBuf {
    let repo = committed(dir);
    assert_eq!(sign_tip(dir, &repo), SIGNED);
    // The tip as it was before it was signed names no commit any more.
    git(&repo, &["reflog", "expire", "--expire=now", "--all"]);
    git(&repo, &["prune", "--expire=now"]);
    git(&repo, &["config", "log.showRoot", "false"]);
    repo
}

/// The id of the last commit of [`MADE`] once it is signed.
const SIGNED: &str = "ea95151aec541c97f4611c5a3acb8e33cfe9b1c3";

/// The simulator's `configured`: no setting changes what the calls print.
fn scripted_signed() -> GitScenario {
    let mut scenario = scripted();
    let head = &mut scenario.repository.as_mut().unwrap().head;
    head.commit = Some(SIGNED.to_owned());
    SIGNED.clone_into(&mut head.made.last_mut().unwrap().commit);
    scenario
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

const CASES: [Case; 3] = [
    ("four commits", committed, scripted),
    (
        "settings that change git's log",
        configured,
        scripted_signed,
    ),
    ("no commit yet", unborn, || {
        GitScenario::clean_on("main").orphan()
    }),
];

/// Each range a cycle's end asks for.
fn ranges() -> Vec<String> {
    let mut ranges = vec!["HEAD".to_owned(), format!("{UNKNOWN}..HEAD")];
    ranges.extend(MADE.iter().map(|(id, ..)| format!("{id}..HEAD")));
    ranges
}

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
fn the_simulator_answers_the_head_and_the_log_of_commits_as_real_git_does() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario().install(&plant.0);
        let mut calls = vec![HEAD_COMMIT.map(str::to_owned).to_vec()];
        for range in ranges() {
            calls.push(
                COMMITS
                    .iter()
                    .map(|part| (*part).to_owned())
                    .chain([range])
                    .collect(),
            );
        }
        for call in calls {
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

/// What the store learns of a scenario: the head, and the commits of each range by their
/// subjects.
type Learned = (Option<String>, Vec<Option<Vec<Commit>>>);

fn learned(git: &YardGit, dir: &Path) -> Learned {
    let head = git.head(dir).unwrap();
    let mut commits = vec![git.commits(dir, None).unwrap()];
    for from in [UNKNOWN, "", "-x"]
        .into_iter()
        .chain(MADE.iter().map(|(id, ..)| *id))
    {
        commits.push(git.commits(dir, Some(from)).unwrap());
    }
    (head, commits)
}

#[test]
fn the_store_learns_the_same_commits_from_the_simulator_and_real_git() {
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
fn the_commits_since_a_commit_are_those_the_head_reaches_and_it_does_not_with_their_lines() {
    let repository = Scratch::new();
    let dir = committed(&repository);
    let git = YardGit::from_command(real_git);
    assert_eq!(git.head(&dir).unwrap().as_deref(), Some(MADE[3].0));
    let since = git.commits(&dir, Some(MADE[0].0)).unwrap().unwrap();
    let subjects: Vec<&str> = since.iter().map(|commit| commit.subject.as_str()).collect();
    assert_eq!(subjects, ["Add two", "A binary", "Nothing"]);
    let two = &since[0];
    assert_eq!(two.hash, MADE[1].0);
    assert_eq!(two.author, "Plant <plant@example.invalid>");
    assert_eq!(two.at, yardlog::Time::from_unix_seconds(MADE[1].1).unwrap());
    let lines: Vec<(&str, u64, u64)> = two
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.added, file.removed))
        .collect();
    assert_eq!(lines, [("a.txt", 1, 0), ("d/b c.txt", 2, 0)]);
    assert_eq!(since[2].files, []);
    assert_eq!(
        git.commits(&dir, Some(MADE[3].0)).unwrap(),
        Some(Vec::new())
    );
    assert_eq!(git.commits(&dir, Some(UNKNOWN)).unwrap(), None);
    assert_eq!(git.head(&unborn(&repository)).unwrap(), None);
}

#[test]
fn no_setting_of_git_s_log_changes_the_commits_or_what_the_store_learns_of_each() {
    let git = YardGit::from_command(real_git);
    let (usual, changed) = (Scratch::new(), Scratch::new());
    let (plain, configured) = (committed(&usual), configured(&changed));
    let mut expected = git.commits(&plain, None).unwrap().unwrap();
    // Signing the tip gives it another id and changes nothing else of it.
    SIGNED.clone_into(&mut expected[3].hash);
    assert_eq!(git.commits(&configured, None).unwrap(), Some(expected));
}
