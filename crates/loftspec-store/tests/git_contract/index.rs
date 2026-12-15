//! The git contract for what a commit would hold: each scenario changes, stages, adds and renames
//! files in a scratch repository with real git and scripts the same status for the simulator,
//! and the two must list the staged paths, the tracked paths changed and those a commit's
//! pathspecs name alike, byte for byte, and give the repository port the same files a commit
//! would hold, with `--all`, with pathspecs and with `--include`.

use std::path::PathBuf;
use std::process::Command;

use loftspec_store::repository::{CHANGED, Committing, GitCommand, STAGED, UNSTAGED};
use software_plant::GitScenario;

use super::real_git::{git, real_git, reply, simulated};
use crate::common::Scratch;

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

const CASES: [Case; 6] = [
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
    (
        "a file renamed out of spec and a tracked change unstaged",
        |dir| {
            let root = committed(dir);
            git(&dir.0, &["mv", "spec/tags.yaml", "src/tags.yaml"]);
            dir.put("src/lib.rs", "changed\n");
            root
        },
        || {
            clean()
                .renamed("spec/tags.yaml", "src/tags.yaml")
                .with(" M", "src/lib.rs")
        },
    ),
    (
        "under spec a file staged and changed again, one changed unstaged and one untracked",
        |dir| {
            let root = committed(dir);
            dir.put("spec/more.yaml", "more\n");
            git(&dir.0, &["add", "spec/more.yaml"]);
            git(&dir.0, &["commit", "--quiet", "-m", "more"]);
            dir.put("spec/tags.yaml", "staged\n");
            git(&dir.0, &["add", "spec/tags.yaml"]);
            dir.put("spec/tags.yaml", "changed again\n");
            dir.put("spec/more.yaml", "changed\n");
            dir.put("spec/new.yaml", "untracked\n");
            root
        },
        || {
            clean()
                .with("MM", "spec/tags.yaml")
                .with(" M", "spec/more.yaml")
                .with("??", "spec/new.yaml")
        },
    ),
    (
        "under spec a file renamed and changed again, and a hidden file untracked",
        |dir| {
            let root = committed(dir);
            git(&dir.0, &["mv", "spec/tags.yaml", "spec/labels.yaml"]);
            dir.put("spec/labels.yaml", "changed\n");
            dir.put("spec/.DS_Store", "finder\n");
            root
        },
        || {
            clean()
                .renamed_as("RM", "spec/tags.yaml", "spec/labels.yaml")
                .with("??", "spec/.DS_Store")
        },
    ),
];

/// The pathspecs each scenario's commit is given, as the guard passes them on.
const PATHSPECS: [&[&str]; 3] = [&["spec"], &["src/lib.rs", "spec/"], &["."]];

/// What a commit is given in each scenario, beside its pathspecs: `--all`, then `--include`.
fn committing() -> Vec<Committing> {
    let mut shapes = vec![
        Committing::default(),
        Committing {
            all: true,
            ..Committing::default()
        },
    ];
    for paths in PATHSPECS {
        for include in [false, true] {
            shapes.push(Committing {
                include,
                paths: paths.iter().map(|path| (*path).to_owned()).collect(),
                ..Committing::default()
            });
        }
    }
    shapes
}

#[test]
fn the_simulator_lists_the_staged_and_the_unstaged_paths_as_real_git_does() {
    for (name, build, scenario) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let simulator = scenario().install(&plant.0);
        let changed = PATHSPECS.map(|paths| [&CHANGED[..], paths].concat());
        let calls = [&STAGED[..], &UNSTAGED[..]]
            .into_iter()
            .chain(changed.iter().map(Vec::as_slice));
        for call in calls {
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
        for commit in committing() {
            let expected = real.committed(&root, &commit).unwrap();
            assert_eq!(
                simulator.committed(&root, &commit).unwrap(),
                expected,
                "{name}, {commit:?}"
            );
            let behind = real
                .left_behind(&root, &real.held(&root, &commit).unwrap())
                .unwrap();
            let held = simulator.held(&root, &commit).unwrap();
            assert_eq!(
                simulator.left_behind(&root, &held).unwrap(),
                behind,
                "{name}, {commit:?}: left behind"
            );
        }
    }
    let repository = Scratch::new();
    let (_, build, _) = CASES[1];
    let root = build(&repository);
    let real = GitCommand::from_command(real_git);
    let all = |all| Committing {
        all,
        ..Committing::default()
    };
    assert_eq!(
        real.committed(&root, &all(false)).unwrap(),
        ["spec/tags.yaml", "src/new.rs"]
    );
    assert_eq!(
        real.committed(&root, &all(true)).unwrap(),
        ["README.md", "spec/tags.yaml", "src/new.rs"]
    );
    let only = |include| Committing {
        include,
        paths: vec!["README.md".to_owned()],
        ..Committing::default()
    };
    assert_eq!(real.committed(&root, &only(false)).unwrap(), ["README.md"]);
    assert_eq!(
        real.committed(&root, &only(true)).unwrap(),
        ["README.md", "spec/tags.yaml", "src/new.rs"]
    );
    let repository = Scratch::new();
    let (_, build, _) = CASES[3];
    let root = build(&repository);
    assert_eq!(
        real.committed(&root, &all(false)).unwrap(),
        ["spec/tags.yaml", "src/tags.yaml"],
        "a rename is its two paths"
    );
}

#[test]
fn the_port_names_what_a_commit_would_leave_behind_under_spec() {
    let repository = Scratch::new();
    let (_, build, _) = CASES[4];
    let root = build(&repository);
    let real = GitCommand::from_command(real_git);
    let behind = |commit: Committing| {
        let held = real.held(&root, &commit).unwrap();
        real.left_behind(&root, &held).unwrap()
    };
    assert_eq!(
        behind(Committing::default()),
        ["spec/more.yaml", "spec/new.yaml", "spec/tags.yaml"],
        "a plain commit leaves the unstaged changes and the untracked file"
    );
    let all = Committing {
        all: true,
        ..Committing::default()
    };
    assert_eq!(
        behind(all),
        ["spec/new.yaml"],
        "--all leaves the untracked file"
    );
    let named = |paths: &[&str]| Committing {
        paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        ..Committing::default()
    };
    assert_eq!(behind(named(&["spec"])), ["spec/new.yaml"]);
    assert_eq!(
        behind(named(&["spec/tags.yaml"])),
        ["spec/more.yaml", "spec/new.yaml"],
        "a pathspec leaves out the changes it does not name"
    );
    let (_, build, _) = CASES[5];
    let repository = Scratch::new();
    let root = build(&repository);
    let all = Committing {
        all: true,
        ..Committing::default()
    };
    let held = real.held(&root, &all).unwrap();
    assert_eq!(
        real.left_behind(&root, &held).unwrap(),
        Vec::<String>::new(),
        "--all holds both paths of a rename changed again, and a hidden file is not the tree's"
    );
    let held = real.held(&root, &Committing::default()).unwrap();
    assert_eq!(
        real.left_behind(&root, &held).unwrap(),
        ["spec/labels.yaml"],
        "a plain commit leaves the change to the new path behind, not the path it left"
    );
    let (_, build, _) = CASES[1];
    let repository = Scratch::new();
    let root = build(&repository);
    let held = real.held(&root, &Committing::default()).unwrap();
    let staged = real.left_behind(&root, &held);
    assert_eq!(
        staged.unwrap(),
        Vec::<String>::new(),
        "a staged change is held"
    );
}
