//! The git contract for the commit checked out: each scenario commits in a scratch repository
//! with real git, a first commit, a later one and an amend of it, or none at all, and scripts
//! the same head commit for the simulator, and the two must name the commit and list its paths
//! alike, byte for byte, and give the repository port the same answers.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::Scratch;
use crate::real_git::{git, git_output, real_git, reply, simulated};
use loftspec_store::repository::{GitCommand, HEAD, HEAD_FILES};
use software_plant::GitScenario;

fn initialized(dir: &Scratch) -> PathBuf {
    git(&dir.0, &["init", "--quiet", "-b", "main"]);
    dir.0.clone()
}

/// A first commit of `spec/tags.yaml`, `README.md` and `old.txt`.
fn first(dir: &Scratch) -> PathBuf {
    let root = initialized(dir);
    dir.put("spec/tags.yaml", "tags\n");
    dir.put("README.md", "readme\n");
    dir.put("old.txt", "old\n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "first"]);
    root
}

/// A second commit that changes a file under `spec/`, adds one, removes one and renames one.
fn second(dir: &Scratch) -> PathBuf {
    let root = first(dir);
    dir.put("spec/tags.yaml", "changed\n");
    dir.put("src/lib.rs", "lib\n");
    git(&root, &["rm", "--quiet", "old.txt"]);
    std::fs::create_dir(root.join("docs")).unwrap();
    git(&root, &["mv", "README.md", "docs/README.md"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "second"]);
    root
}

/// The second commit amended to hold one more file.
fn amended(dir: &Scratch) -> PathBuf {
    let root = second(dir);
    dir.put("notes.txt", "notes\n");
    git(&root, &["add", "notes.txt"]);
    git(&root, &["commit", "--quiet", "--amend", "--no-edit"]);
    root
}

type Case = (
    &'static str,
    fn(&Scratch) -> PathBuf,
    &'static [&'static str],
);

const CASES: [Case; 4] = [
    ("before the first commit", initialized, &[]),
    (
        "a first commit",
        first,
        &["README.md", "old.txt", "spec/tags.yaml"],
    ),
    (
        "a commit that changes, adds, removes and renames",
        second,
        &[
            "README.md",
            "docs/README.md",
            "old.txt",
            "spec/tags.yaml",
            "src/lib.rs",
        ],
    ),
    (
        "an amended commit",
        amended,
        &[
            "README.md",
            "docs/README.md",
            "notes.txt",
            "old.txt",
            "spec/tags.yaml",
            "src/lib.rs",
        ],
    ),
];

/// The scenario that scripts the head commit real git gives `root`, changing `files`.
fn scripted(root: &Path, files: &[&str]) -> GitScenario {
    let head = git_output(root, &HEAD);
    let scenario = GitScenario::clean_on("main");
    if head.status.success() {
        scenario.head(String::from_utf8_lossy(&head.stdout).trim_end(), files)
    } else {
        scenario
    }
}

#[test]
fn the_simulator_names_the_head_commit_and_lists_its_paths_as_real_git_does() {
    for (name, build, files) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let simulator = scripted(&root, files).install(&plant.0);
        let mut calls = vec![&HEAD[..]];
        if !files.is_empty() {
            calls.push(&HEAD_FILES[..]);
        }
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
fn the_port_reads_the_same_head_commit_from_the_simulator_and_real_git() {
    let mut heads = Vec::new();
    for (name, build, files) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let real = GitCommand::from_command(real_git);
        let simulator = simulated(&scripted(&root, files), &plant.0);
        let head = real.head(&root).unwrap();
        assert_eq!(simulator.head(&root).unwrap(), head, "{name}");
        assert_eq!(head.is_some(), !files.is_empty(), "{name}");
        if head.is_some() {
            let listed = real.head_files(&root).unwrap();
            assert_eq!(listed, files, "{name}");
            assert_eq!(simulator.head_files(&root).unwrap(), listed, "{name}");
        }
        heads.push(head);
    }
    assert_ne!(heads[2], heads[3], "an amend checks out a new commit");
}
