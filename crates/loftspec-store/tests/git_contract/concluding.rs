//! The git contract for whether a `git commit` concludes a merge, a cherry-pick or a revert that
//! stopped on a conflict: each scenario stops real git in a scratch repository and scripts the
//! simulator with the commit real git stopped on, and the two must answer each call alike and
//! give the repository port the same answer.

use std::path::Path;
use std::process::Command;

use loftspec_store::repository::{CHERRY_PICK_HEAD, GitCommand, MERGE_HEAD, REVERT_HEAD};
use software_plant::GitScenario;

use super::real_git::{git, git_output, real_git, reply, simulated};
use crate::common::Scratch;

/// A repository on `main` whose last commit and the branch `other` both changed `notes.txt`.
fn two_sides(dir: &Scratch) {
    dir.put("notes.txt", "start\n");
    git(&dir.0, &["init", "--quiet", "-b", "main"]);
    git(&dir.0, &["add", "."]);
    git(&dir.0, &["commit", "--quiet", "-m", "start"]);
    git(&dir.0, &["checkout", "--quiet", "-b", "other"]);
    dir.put("notes.txt", "other\n");
    git(&dir.0, &["commit", "--quiet", "-am", "other"]);
    git(&dir.0, &["checkout", "--quiet", "main"]);
    dir.put("notes.txt", "main\n");
    git(&dir.0, &["commit", "--quiet", "-am", "main"]);
}

/// What `git rev-parse` prints for `revision`, without its newline.
fn rev(dir: &Path, revision: &str) -> String {
    let output = git_output(dir, &["rev-parse", revision]);
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

/// Runs a setup command of real git in `dir` that stops on a conflict.
fn stops(dir: &Path, args: &[&str]) {
    assert!(
        !git_output(dir, args).status.success(),
        "git {args:?} stops"
    );
}

/// One scenario: how real git stops, the scenario that scripts the simulator alike, and whether
/// a commit there concludes what stopped.
type Case = (&'static str, fn(&Scratch) -> GitScenario, bool);

const CASES: [Case; 4] = [
    (
        "nothing stopped",
        |dir| {
            two_sides(dir);
            GitScenario::clean_on("main")
        },
        false,
    ),
    (
        "merge",
        |dir| {
            two_sides(dir);
            stops(&dir.0, &["merge", "--quiet", "other"]);
            GitScenario::clean_on("main").merging(&rev(&dir.0, "MERGE_HEAD"))
        },
        true,
    ),
    (
        "cherry-pick",
        |dir| {
            two_sides(dir);
            stops(&dir.0, &["cherry-pick", "other"]);
            GitScenario::clean_on("main").picking(&rev(&dir.0, "CHERRY_PICK_HEAD"))
        },
        true,
    ),
    (
        "revert",
        |dir| {
            two_sides(dir);
            git(&dir.0, &["merge", "--quiet", "-s", "ours", "other"]);
            dir.put("notes.txt", "later\n");
            git(&dir.0, &["commit", "--quiet", "-am", "later"]);
            stops(&dir.0, &["revert", "--no-edit", "HEAD~1^2"]);
            GitScenario::clean_on("main").reverting(&rev(&dir.0, "REVERT_HEAD"))
        },
        true,
    ),
];

#[test]
fn the_simulator_answers_whether_a_cherry_pick_or_a_revert_stopped_as_real_git_does() {
    for (name, build, _) in CASES {
        let repository = Scratch::new();
        let scenario = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario.install(&plant.0);
        for call in [MERGE_HEAD, CHERRY_PICK_HEAD, REVERT_HEAD] {
            let real = real_git()
                .arg("-C")
                .arg(&repository.0)
                .args(call)
                .output()
                .unwrap();
            let mut command = Command::new("git");
            simulator.apply(&mut command);
            let simulated = command
                .arg("-C")
                .arg(&repository.0)
                .args(call)
                .output()
                .unwrap();
            assert_eq!(reply(&simulated), reply(&real), "{name}: git {call:?}");
        }
    }
}

#[test]
fn the_port_reads_whether_a_commit_concludes_what_stopped_alike_from_the_simulator_and_real_git() {
    for (name, build, concludes) in CASES {
        let repository = Scratch::new();
        let scenario = build(&repository);
        let plant = Scratch::new();
        let real = GitCommand::from_command(real_git).concluding(&repository.0);
        assert_eq!(real.ok(), Some(concludes), "{name}: git");
        assert_eq!(
            simulated(&scenario, &plant.0)
                .concluding(&repository.0)
                .ok(),
            Some(concludes),
            "{name}: simulator"
        );
    }
}
