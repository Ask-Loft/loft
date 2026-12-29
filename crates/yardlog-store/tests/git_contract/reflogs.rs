//! The git contract of the reflogs read with when each entry was written, which an opening of Yard
//! Log reads where a branch was cut from `HEAD`: real git in a scratch repository and the simulator
//! scripted from what real git wrote must print them alike, byte for byte, and give the opening
//! the same branch it was cut from.

use std::path::Path;
use std::process::Command;

use software_plant::GitScenario;
use software_plant::real_git::{git, git_output, real_git};
use yardlog_store::git::{REFLOG, REFLOG_TIMES, YardGit};

use super::{answered_alike, committed, cut_from, reply};
use crate::common::{Scratch, simulated};

/// How a scenario cut `topic` from `HEAD` in the repository `committed` made, and the local branch
/// it was cut from.
type Cut = (&'static str, fn(&Path), Option<&'static str>);

const CUTS: [Cut; 4] = [
    (
        "cut from HEAD while on a local branch",
        |repo| {
            git(repo, &["branch", "feat"]);
            git(repo, &["switch", "--quiet", "feat"]);
            git(repo, &["switch", "--quiet", "-c", "topic"]);
        },
        Some("feat"),
    ),
    (
        "cut from HEAD again a second later, a branch of its name deleted before",
        |repo| {
            git(repo, &["branch", "develop"]);
            git(repo, &["switch", "--quiet", "-c", "topic"]);
            git(repo, &["switch", "--quiet", "main"]);
            git(repo, &["branch", "--quiet", "-D", "topic"]);
            later(repo, &["switch", "--quiet", "develop"]);
            later(repo, &["switch", "--quiet", "-c", "topic"]);
        },
        Some("develop"),
    ),
    (
        "cut from HEAD, then checked out again from another branch a second later",
        |repo| {
            git(repo, &["branch", "develop"]);
            git(repo, &["switch", "--quiet", "develop"]);
            git(repo, &["switch", "--quiet", "-c", "topic"]);
            git(repo, &["switch", "--quiet", "main"]);
            later(repo, &["switch", "--quiet", "topic"]);
        },
        Some("develop"),
    ),
    (
        "cut from HEAD, then checked out again from another branch in the same second",
        |repo| {
            later(repo, &["branch", "develop"]);
            later(repo, &["switch", "--quiet", "develop"]);
            later(repo, &["switch", "--quiet", "-c", "topic"]);
            later(repo, &["switch", "--quiet", "main"]);
            later(repo, &["switch", "--quiet", "topic"]);
        },
        Some("develop"),
    ),
];

/// Runs real git in `repo` with `args`, its reflog entries written later than any other step's,
/// as git writes them at the committer's date.
fn later(repo: &Path, args: &[&str]) {
    let status = (real_git().arg("-C").arg(repo).args(args))
        .env("GIT_COMMITTER_DATE", "@4000000000 +0000")
        .status();
    assert!(status.unwrap().success(), "git {args:?}");
}

/// The reflog call with times for `reference`.
fn timed(reference: &str) -> Vec<&str> {
    REFLOG_TIMES.into_iter().chain([reference, "--"]).collect()
}

/// Each entry real git's reflog of `reference` holds in `repo`, newest first, with when it was
/// written.
fn entries(repo: &Path, reference: &str) -> Vec<(u64, String)> {
    let printed = git_output(repo, &timed(reference)).stdout;
    (String::from_utf8_lossy(&printed).lines())
        .map(|line| {
            let (_, entry) = line.split_once("@{").unwrap();
            let (at, subject) = entry.split_once("} ").unwrap();
            (at.parse().unwrap(), subject.to_owned())
        })
        .collect()
}

/// The simulator's scenario of `repo` on `topic`: its local branches, and the reflogs of `HEAD`
/// and of `topic` as real git wrote them, with when.
fn scripted(repo: &Path) -> GitScenario {
    let printed = git_output(repo, &["rev-parse", "HEAD"]).stdout;
    let head = String::from_utf8_lossy(&printed).trim().to_owned();
    let mut scenario = GitScenario::clean_on("topic");
    for (at, subject) in entries(repo, "HEAD").iter().rev() {
        scenario = scenario.logged(&head, *at, subject, &[]);
    }
    let listed = git_output(
        repo,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads/"],
    );
    for branch in String::from_utf8_lossy(&listed.stdout).lines() {
        scenario = scenario.with_branch(branch);
    }
    let topic = entries(repo, "refs/heads/topic");
    let subjects: Vec<&str> = topic.iter().map(|(_, subject)| subject.as_str()).collect();
    scenario
        .with_reflog("topic", &subjects)
        .with_reflog_at("topic", topic.last().unwrap().0)
}

#[test]
fn the_simulator_prints_the_reflogs_with_their_times_as_real_git_does_and_reads_the_same_cut() {
    let real = YardGit::from_command(real_git);
    for (name, cut, expected) in CUTS {
        let repository = Scratch::new();
        let repo = committed(&repository);
        cut(&repo);
        let scenario = scripted(&repo);
        let plant = Scratch::new();
        let simulator = scenario.install(&plant.0);
        for reference in ["HEAD", "refs/heads/topic", "refs/heads/nope"] {
            let call = timed(reference);
            let real = real_git().arg("-C").arg(&repo).args(&call).output();
            let simulated = (simulator.apply(&mut Command::new("git")))
                .arg("-C")
                .arg(&repo)
                .args(&call)
                .output();
            assert_eq!(
                reply(&simulated.unwrap()),
                reply(&real.unwrap()),
                "{name}: git {call:?}"
            );
        }
        let plant = Scratch::new();
        let from = cut_from(&simulated(&scenario, &plant.0), &repo, "topic").unwrap();
        assert_eq!(from, cut_from(&real, &repo, "topic").unwrap(), "{name}");
        assert_eq!(from.as_deref(), expected, "{name}");
    }
}

#[test]
fn a_branch_whose_reflog_the_scenario_gives_no_time_was_written_as_the_oldest_entry_of_head() {
    let repository = Scratch::new();
    let repo = committed(&repository);
    later(&repo, &["switch", "--quiet", "-c", "topic"]);
    let main = entries(&repo, "refs/heads/main");
    let head = entries(&repo, "HEAD");
    assert_eq!(main.last().unwrap().0, head.last().unwrap().0);
    assert_ne!(main.last().unwrap().0, head[0].0, "HEAD moved on later");
    let subjects: Vec<&str> = main.iter().map(|(_, subject)| subject.as_str()).collect();
    let scenario = scripted(&repo).with_reflog("main", &subjects);
    let replies = answered_alike(&repo, &scenario, &[timed("refs/heads/main")]);
    let written = format!("main@{{{}}} {}\n", main[0].0, main[0].1);
    assert_eq!(replies[0].1, written.into_bytes());
}

#[test]
fn a_repository_with_no_commit_yet_gives_head_no_reflog_for_both() {
    let repository = Scratch::new();
    let repo = repository.0.join("unborn");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "-b", "main"]);
    let untimed: Vec<&str> = REFLOG.into_iter().chain(["HEAD", "--"]).collect();
    let calls = [untimed, timed("HEAD")];
    let replies = answered_alike(&repo, &GitScenario::clean_on("main"), &calls);
    let bad = (
        Some(128),
        Vec::new(),
        "fatal: bad revision 'HEAD'\n".to_owned(),
    );
    assert_eq!(replies, [bad.clone(), bad]);
}

#[test]
fn a_branch_deleted_and_cut_again_is_cut_from_the_branch_of_its_latest_cut() {
    let real = YardGit::from_command(real_git);
    let repository = Scratch::new();
    let repo = committed(&repository);
    git(&repo, &["branch", "develop"]);
    git(&repo, &["switch", "--quiet", "-c", "topic"]);
    git(&repo, &["switch", "--quiet", "main"]);
    git(&repo, &["branch", "--quiet", "-D", "topic"]);
    later(&repo, &["switch", "--quiet", "develop"]);
    later(&repo, &["switch", "--quiet", "-c", "topic"]);
    assert_eq!(
        cut_from(&real, &repo, "topic").unwrap().as_deref(),
        Some("develop")
    );
}
