//! The git contract for what a commit would hold: each scenario changes, stages and adds files in
//! a scratch repository with real git and scripts the same status for the simulator, and the two
//! must list the staged paths and the tracked paths changed alike, byte for byte, and give the
//! repository port the same files a commit would hold, with `--all` and without.

use std::path::PathBuf;
use std::process::Command;

use crate::common::Scratch;
use crate::real_git::{git, real_git, reply, simulated};
use loftspec_store::repository::{GitCommand, STAGED, UNSTAGED};
use software_plant::GitScenario;

/// A repository holding `spec/tags.yaml`, `README.md` and `src/lib.rs`, committed on `main`.
fn committed(dir: &Scratch) -> PathBuf {
    dir.put("spec/tags.yaml", "tags\n");
    dir.put("README.md", "readme\n");
    dir.put("src/lib.rs", "lib\n");
    git(&dir.0, &["init", "--quiet", "-b", "main"]);
    git(&dir.0, &["add", "."]);
    git(&dir.0, &["commit", "--quiet", "-m", "start"]);
    dir.0.clone()
}

fn clean() -> GitScenario {
    GitScenario::clean_on("main")
}

type Case = (&'static str, fn(&Scratch) -> PathBuf, fn() -> GitScenario);

const CASES: [Case; 3] = [
    ("clean", committed, clean),
    (
        "staged under spec and elsewhere, a tracked change unstaged and a file untracked",
        |dir| {
            let root = committed(dir);
            dir.put("spec/tags.yaml", "changed\n");
            dir.put("src/new.rs", "new\n");
            git(&dir.0, &["add", "spec/tags.yaml", "src/new.rs"]);
            dir.put("README.md", "changed\n");
            dir.put("notes.txt", "untracked\n");
            root
        },
        || {
            clean()
                .with("M ", "spec/tags.yaml")
                .with("A ", "src/new.rs")
                .with(" M", "README.md")
                .with("??", "notes.txt")
        },
    ),
    (
        "staged and changed again",
        |dir| {
            let root = committed(dir);
            dir.put("src/lib.rs", "staged\n");
            git(&dir.0, &["add", "src/lib.rs"]);
            dir.put("src/lib.rs", "changed again\n");
            root
        },
        || clean().with("MM", "src/lib.rs"),
    ),
];

#[test]
fn the_simulator_lists_the_staged_and_the_unstaged_paths_as_real_git_does() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario().install(&plant.0);
        for call in [&STAGED[..], &UNSTAGED[..]] {
            let real = real_git().arg("-C").arg(&root).args(call).output().unwrap();
            let simulated = simulator
                .apply(&mut Command::new("git"))
                .arg("-C")
                .arg(&root)
                .args(call)
                .output()
                .unwrap();
            assert_eq!(reply(&simulated), reply(&real), "{name}: git {call:?}");
        }
    }
}

#[test]
fn the_port_reads_the_same_files_a_commit_would_hold_from_the_simulator_and_real_git() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let real = GitCommand::from_command(real_git);
        let simulator = simulated(&scenario(), &plant.0);
        for all in [false, true] {
            let expected = real.committed(&root, all).unwrap();
            assert_eq!(
                simulator.committed(&root, all).unwrap(),
                expected,
                "{name}, all: {all}"
            );
        }
    }
    let repository = Scratch::new();
    let (_, build, _) = CASES[1];
    let root = build(&repository);
    let real = GitCommand::from_command(real_git);
    assert_eq!(
        real.committed(&root, false).unwrap(),
        ["spec/tags.yaml", "src/new.rs"]
    );
    assert_eq!(
        real.committed(&root, true).unwrap(),
        ["README.md", "spec/tags.yaml", "src/new.rs"]
    );
}
