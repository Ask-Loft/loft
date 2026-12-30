//! The git contract of Yard Client's calls: each scenario runs against real git in a scratch
//! repository and against the Software Plant's git simulator, and the two must answer each call
//! alike, byte for byte, and give the store the same place, person, branch cut from, branch
//! tracked and answers.

mod cases;

use std::path::Path;
use std::process::{Command, Output};

use crate::common::{Scratch, simulated};
use cases::{CASES, calls, committed};
use software_plant::GitScenario;
use software_plant::real_git::{git, real_git};
use yardlog_store::git::YardGit;
use yardlog_store::{Place, YardStoreError};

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
/// branch it tracks, and whether git's configuration names the remotes `origin` and `nope`.
type Learned = (
    Place,
    bool,
    Vec<Option<String>>,
    [bool; 2],
    [Option<String>; 2],
    [bool; 2],
);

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
            git.cut_from(dir, branch).map_err(reduce)?,
            git.upstream(dir, branch).map_err(reduce)?,
        ),
        None => (None, None),
    };
    let remote = |name| git.is_remote(dir, name).map_err(reduce);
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
    ];
    for (name, cut_from) in expected {
        let (_, build, _) = CASES.iter().find(|case| case.0 == name).unwrap();
        let repository = Scratch::new();
        let dir = build(&repository);
        let place = Place::locate(&real, &dir).unwrap();
        let branch = place.branch.unwrap();
        assert_eq!(
            real.cut_from(&dir, &branch).unwrap().as_deref(),
            cut_from,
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
        real.cut_from(&dir, "topic").unwrap().as_deref(),
        Some("feat"),
        "a branch with commits since it was cut"
    );
    let repository = Scratch::new();
    let repo = repository.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    assert_eq!(
        real.cut_from(&repo, "main").unwrap(),
        None,
        "an unborn branch"
    );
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
