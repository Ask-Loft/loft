//! The git contract of Yard Client's calls: each scenario runs against real git in a scratch
//! repository and against the Software Plant's git simulator, and the two must answer each call
//! alike, byte for byte, and give the store the same place, person, branch cut from, branch
//! tracked and answers.

mod cases;
mod flags;
mod outside;
mod reflogs;
mod worktrees;

use std::path::Path;
use std::process::{Command, Output};

use crate::common::{Scratch, simulated};
use cases::{CASES, calls, committed};
use software_plant::GitScenario;
use software_plant::real_git::{git, real_git};
use yardlog_store::git::YardGit;
use yardlog_store::{Place, YardStoreError};

/// What one call printed and how it exited, with the error message only where git exits 128.
pub(crate) type Reply = (Option<i32>, Vec<u8>, String);

/// What one call printed and how it exited; the error message only where git exits 128.
pub(crate) fn reply(output: &Output) -> Reply {
    let code = output.status.code();
    let stderr = if code == Some(128) {
        String::from_utf8_lossy(&output.stderr).into_owned()
    } else {
        String::new()
    };
    (code, output.stdout.clone(), stderr)
}

/// What real git and the simulator answered alike, and the simulator, as the store asks it.
pub(crate) struct Alike {
    /// Real git's reply to each call, in order.
    pub replies: Vec<Reply>,
    /// The store, asking the simulator as it was installed for the calls.
    pub simulator: YardGit,
    /// The directory the simulator is installed in, kept while the store asks it.
    _plant: Scratch,
}

/// Each of `calls` run in `dir` by real git and by the simulator scripted with `scenario`, which
/// must answer it alike, byte for byte: real git's reply to each, in order, and the simulator.
pub(crate) fn answered_alike<S: AsRef<str>>(
    dir: &Path,
    scenario: &GitScenario,
    calls: &[Vec<S>],
) -> Alike {
    let plant = Scratch::new();
    let installed = scenario.install(&plant.0);
    let answer = |command: &mut Command, call: &[S]| {
        let args = call.iter().map(AsRef::as_ref);
        reply(&command.arg("-C").arg(dir).args(args).output().unwrap())
    };
    let replies = (calls.iter())
        .map(|call| {
            let real = answer(&mut real_git(), call);
            let simulated = answer(installed.apply(&mut Command::new("git")), call);
            let shown: Vec<&str> = call.iter().map(AsRef::as_ref).collect();
            assert_eq!(simulated, real, "git {shown:?}");
            real
        })
        .collect();
    Alike {
        replies,
        simulator: YardGit::from_command(move || installed.git()),
        _plant: plant,
    }
}

#[test]
fn the_simulator_answers_each_of_yard_client_s_calls_as_real_git_does() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario(&repository.0).install(&plant.0);
        for call in calls() {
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

/// What the store learns of a worktree: where it is, whether `.yard/` is ignored, the person,
/// whether HEAD holds each of two Yard Logs, the local branch its branch was cut from and the
/// branch it tracks, whether git's configuration names the remotes `origin` and `nope`, and
/// whether each of [`NAMES`] names a branch of the repository, with the reference it reads as
/// the base.
type Learned = (
    Place,
    bool,
    Vec<Option<String>>,
    [bool; 2],
    [Option<String>; 2],
    [bool; 2],
    Vec<(bool, String)>,
);

/// The names the store is asked whether they name a branch of the repository, and as which
/// reference each reads as the base.
const NAMES: [&str; 6] = ["main", "origin/main", "feature", "develop", "nope", "HEAD"];

/// The default base the contract's openings give, which no branch can be named, so that an opening
/// that records it found no branch its branch was cut from.
const NO_BASE: &str = "-";

/// The local branch git says `branch` was cut from, as an opening of its Yard Log that names no
/// base finds it.
fn cut_from(git: &YardGit, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
    let opening = git.opening_base(dir, branch, None, NO_BASE)?;
    Ok((opening.name != NO_BASE).then_some(opening.name))
}

/// Whether `name` names a branch of the repository, as an opening that names it as its base finds.
fn names_branch(git: &YardGit, dir: &Path, name: &str) -> Result<bool, YardStoreError> {
    Ok(git.opening_base(dir, "", Some(name), NO_BASE)?.known)
}

/// What the store learns of a scenario, with an error reduced to what a command acts on.
fn learned(git: &YardGit, dir: &Path) -> Result<Learned, String> {
    let reduce = |error: YardStoreError| match error {
        YardStoreError::NotARepository(_) => "not a repository".to_owned(),
        other => other.to_string(),
    };
    let place = Place::locate(git, dir).map_err(reduce)?;
    let person = git.person(dir).map_err(reduce)?;
    let holds = |path| git.holds(dir, "HEAD", path).map_err(reduce);
    let (cut_from, upstream) = match &place.branch {
        Some(branch) => (
            cut_from(git, dir, branch).map_err(reduce)?,
            git.upstream(dir, branch).map_err(reduce)?,
        ),
        None => (None, None),
    };
    let remote = |name| git.is_remote(dir, name).map_err(reduce);
    let names = (NAMES.iter())
        .map(|name| {
            let named = names_branch(git, dir, name).map_err(reduce)?;
            Ok((named, git.fetched_base(dir, name).map_err(reduce)?))
        })
        .collect::<Result<_, String>>()?;
    Ok((
        place,
        git.ignores_yard(dir).map_err(reduce)?,
        vec![person.name, person.email],
        [
            holds(".yard/main/yardlog.yaml")?,
            holds(".yard/other/yardlog.yaml")?,
        ],
        [cut_from, upstream],
        [remote("origin")?, remote("nope")?],
        names,
    ))
}

#[test]
fn the_store_learns_the_same_from_the_simulator_and_real_git() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let plant = Scratch::new();
        let real = YardGit::from_command(real_git);
        assert_eq!(
            learned(&simulated(&scenario(&repository.0), &plant.0), &dir),
            learned(&real, &dir),
            "{name}"
        );
    }
}

#[test]
fn a_linked_worktree_is_its_own_tree_with_its_own_git_directory_and_the_repository_s_common_one() {
    let repository = Scratch::new();
    let (_, build, _) = CASES[6];
    let dir = build(&repository);
    let place = Place::locate(&YardGit::from_command(real_git), &dir).unwrap();
    assert_eq!(place.tree, repository.0.join("wt"));
    assert_eq!(place.branch.as_deref(), Some("other"));
    assert_eq!(place.common_dir, repository.0.join("repo/.git"));
    assert_eq!(
        place.git_yard,
        repository.0.join("repo/.git/worktrees/wt/yard")
    );
}

#[test]
fn a_branch_is_cut_from_the_local_branch_its_reflog_names_and_from_none_otherwise() {
    let real = YardGit::from_command(real_git);
    let expected = [
        ("clean on main", None),
        ("a linked worktree", None),
        ("cut from a local branch", Some("feat")),
        ("cut from a revision that names no branch", None),
        ("cut from a branch, its reflog emptied", None),
        ("cut from HEAD while on a local branch", Some("feat")),
        ("cut from a detached HEAD", None),
    ];
    for (name, expected_from) in expected {
        let (_, build, _) = CASES.iter().find(|case| case.0 == name).unwrap();
        let repository = Scratch::new();
        let dir = build(&repository);
        let place = Place::locate(&real, &dir).unwrap();
        let branch = place.branch.unwrap();
        assert_eq!(
            cut_from(&real, &dir, &branch).unwrap().as_deref(),
            expected_from,
            "{name}"
        );
    }
    let repository = Scratch::new();
    let (_, build, _) = CASES
        .iter()
        .find(|case| case.0 == "cut from a local branch")
        .unwrap();
    let dir = build(&repository);
    git(&dir, &["commit", "--quiet", "--allow-empty", "-m", "later"]);
    assert_eq!(
        cut_from(&real, &dir, "topic").unwrap().as_deref(),
        Some("feat"),
        "a branch with commits since it was cut"
    );
    let repository = Scratch::new();
    let repo = repository.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    assert_eq!(
        cut_from(&real, &repo, "main").unwrap(),
        None,
        "an unborn branch"
    );
}

#[test]
fn a_base_an_opening_takes_is_one_the_fetched_base_resolves_to_a_reference_the_repository_holds() {
    let real = YardGit::from_command(real_git);
    let repository = Scratch::new();
    let repo = committed(&repository);
    git(
        &repo,
        &["remote", "add", "origin", "https://example.com/r.git"],
    );
    git(
        &repo,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    );
    for name in ["origin/develop", "develop"] {
        assert!(names_branch(&real, &repo, name).unwrap(), "{name}");
        let fetched = real.fetched_base(&repo, name).unwrap();
        let held = software_plant::real_git::git_output(&repo, &["show-ref", "--verify", &fetched]);
        assert!(held.status.success(), "{name} resolves to {fetched}");
    }
}

#[test]
fn the_head_a_clone_keeps_of_its_remote_names_no_base() {
    let real = YardGit::from_command(real_git);
    let repository = Scratch::new();
    let repo = committed(&repository);
    git(
        &repo,
        &["remote", "add", "origin", "https://example.com/r.git"],
    );
    git(
        &repo,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    );
    git(
        &repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
        ],
    );
    for name in ["HEAD", "origin/HEAD"] {
        assert!(!names_branch(&real, &repo, name).unwrap(), "{name}");
    }
}

#[test]
fn a_base_no_local_branch_holds_takes_no_upstream_of_a_branch_below_its_name() {
    let repository = Scratch::new();
    let dir = cases::with_remotes(&repository);
    let below = ["feature/lend", "origin/develop"];
    git(&dir, &["branch", "--quiet", "--track", below[0], below[1]]);
    let scenario = cases::remotes(&repository.0).tracking(below[0], below[1]);
    let plant = Scratch::new();
    for store in [
        YardGit::from_command(real_git),
        simulated(&scenario, &plant.0),
    ] {
        assert_eq!(store.upstream(&dir, "feature").unwrap(), None);
        assert_eq!(
            store.fetched_base(&dir, "feature").unwrap(),
            "refs/remotes/origin/feature"
        );
    }
}

#[test]
fn a_branch_tracks_the_upstream_git_s_configuration_names_and_none_otherwise() {
    let real = YardGit::from_command(real_git);
    let expected = [
        ("clean on main", None, false),
        ("cut from a local branch", None, false),
        ("tracking a remote branch", Some("origin/main"), true),
        ("tracking a local branch", Some("main"), false),
    ];
    for (name, upstream, origin) in expected {
        let (_, build, _) = CASES.iter().find(|case| case.0 == name).unwrap();
        let repository = Scratch::new();
        let dir = build(&repository);
        let branch = Place::locate(&real, &dir).unwrap().branch.unwrap();
        let tracked = real.upstream(&dir, &branch).unwrap();
        assert_eq!(tracked.as_deref(), upstream, "{name}");
        assert_eq!(real.is_remote(&dir, "origin").unwrap(), origin, "{name}");
        assert!(!real.is_remote(&dir, "nope").unwrap(), "{name}");
        assert_eq!(real.upstream(&dir, "nope").unwrap(), None, "{name}");
    }
}

#[test]
fn a_name_names_a_local_branch_a_remote_tracking_one_or_one_remote_s_branch_of_that_name() {
    let real = YardGit::from_command(real_git);
    let expected = [
        ("clean on main", [true, false, false, false, false, false]),
        (
            "remotes' branches beside the local ones",
            [true, true, true, false, false, false],
        ),
    ];
    for (name, names) in expected {
        let (_, build, _) = CASES.iter().find(|case| case.0 == name).unwrap();
        let repository = Scratch::new();
        let dir = build(&repository);
        for (branch, named) in NAMES.iter().zip(names) {
            assert_eq!(
                names_branch(&real, &dir, branch).unwrap(),
                named,
                "{name}: {branch}"
            );
        }
    }
}

#[test]
fn a_revision_that_names_nothing_holds_no_path() {
    let repository = Scratch::new();
    let dir = committed(&repository);
    let real = YardGit::from_command(real_git);
    for revision in ["no-such-branch", "-x", ""] {
        assert!(
            !real
                .holds(&dir, revision, ".yard/main/yardlog.yaml")
                .unwrap(),
            "{revision:?}"
        );
    }
}

#[test]
fn asking_git_changes_no_file_of_the_repository() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let dir = build(&repository);
        let before = repository.snapshot();
        let _ = learned(&YardGit::from_command(real_git), &dir);
        let plant = Scratch::new();
        let _ = learned(&simulated(&scenario(&repository.0), &plant.0), &dir);
        let after = repository.snapshot();
        let changed: Vec<&String> = before
            .keys()
            .chain(after.keys())
            .filter(|path| before.get(*path) != after.get(*path))
            .collect();
        assert!(changed.is_empty(), "{name}: changed {changed:?}");
    }
}

#[test]
fn a_scripted_git_error_is_reported_with_its_call_and_message() {
    let plant = Scratch::new();
    let scenario = GitScenario::clean_on("main").failing(
        software_plant::git::Call::Yard(software_plant::git::YardCall::Locate),
        128,
        "fatal: something broke\n",
    );
    let error = Place::locate(&simulated(&scenario, &plant.0), &plant.0).unwrap_err();
    assert!(
        matches!(&error, YardStoreError::Port(loft_ports::PortError::Git { call, message })
            if call == "rev-parse --show-toplevel --git-common-dir --git-path yard" && message == "fatal: something broke"),
        "{error}"
    );
}

#[test]
fn status_finds_the_same_file_times_for_changed_and_untracked_files_but_skips_ignored_files() {
    use std::fs::File;
    use std::time::{Duration, UNIX_EPOCH};

    let repo = Scratch::new();
    let dir = committed(&repo);
    repo.put("repo/.git/info/exclude", "ignored\n");
    let plant = Scratch::new();
    let scenario = GitScenario::clean_on("main")
        .with(" M", "sub/deep/file")
        .with("??", "new file")
        .with("??", "ignored")
        .ignoring("ignored");
    let fake = simulated(&scenario, &plant.0);
    for second in [1_800_000_000, 1_800_000_009] {
        for (file, offset) in [("sub/deep/file", 0), ("new file", 1), ("ignored", 2)] {
            let f = File::create(dir.join(file)).unwrap();
            f.set_modified(UNIX_EPOCH + Duration::from_secs(second + offset))
                .unwrap();
        }
        for git in [&fake, &YardGit::from_command(real_git)] {
            let mut times = git.modified(&dir, "main").unwrap();
            times.sort_unstable();
            assert_eq!(times, [second, second + 1]);
            assert!(git.modified(&dir, "other").is_err());
        }
    }
}

#[test]
fn replacing_a_tracked_directory_leaves_other_writes_visible() {
    use std::time::{Duration, UNIX_EPOCH};

    let repo = Scratch::new();
    let dir = committed(&repo);
    std::fs::remove_dir_all(dir.join("sub")).unwrap();
    let plant = Scratch::new();
    let scenario = GitScenario::clean_on("main")
        .with(" D", "sub/deep/file")
        .with("??", "sub")
        .with("??", "another");
    let fake = simulated(&scenario, &plant.0);
    for (name, second) in [("sub", 1_800_000_000), ("another", 1_800_000_004)] {
        std::fs::File::create(dir.join(name))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(second))
            .unwrap();
    }
    for git in [&YardGit::from_command(real_git), &fake] {
        let mut times = git.modified(&dir, "main").unwrap();
        times.sort_unstable();
        assert_eq!(times, [1_800_000_000, 1_800_000_004]);
    }
}

#[cfg(unix)]
#[test]
fn a_status_blocked_opening_its_index_times_out_like_the_scripted_stall() {
    let repo = Scratch::new();
    let dir = committed(&repo);
    // Opening the index for reading cannot complete. No process opens the writer.
    let index = repo.0.join("index-pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&index)
            .status()
            .unwrap()
            .success()
    );
    let real = YardGit::from_command(move || {
        let mut git = real_git();
        git.env("GIT_INDEX_FILE", &index);
        git
    });
    let plant = Scratch::new();
    let fake = simulated(&GitScenario::clean_on("main").stalling_status(), &plant.0);
    for git in [real, fake] {
        assert_eq!(
            git.modified(&dir, "main").unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
    }
}
