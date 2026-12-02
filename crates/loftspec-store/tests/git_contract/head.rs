//! The git contract for the commit checked out and the commits made: each scenario commits,
//! amends, checks out or resets in a scratch repository with real git, and scripts the reflog
//! and the paths of each commit real git gives for the simulator; the two must name the head
//! commit, walk the reflog and list each commit's paths alike, byte for byte, and give the
//! repository port the same answers.

use std::path::{Path, PathBuf};
use std::process::Command;

use loftspec_store::repository::{COMMIT_FILES, GitCommand, HEAD, Logged, REFLOG, REFLOG_OF};
use software_plant::GitScenario;

use super::real_git::{git, real_git, reply, simulated};
use crate::common::Scratch;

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

/// A branch checked out with a commit of its own, then `main` checked out again.
fn checked_out(dir: &Scratch) -> PathBuf {
    let root = first(dir);
    git(&root, &["checkout", "--quiet", "-b", "other"]);
    dir.put("src/lib.rs", "lib\n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "other"]);
    git(&root, &["checkout", "--quiet", "main"]);
    root
}

/// The second commit reset away.
fn reset(dir: &Scratch) -> PathBuf {
    let root = second(dir);
    git(&root, &["reset", "--quiet", "--hard", "HEAD~1"]);
    root
}

type Case = (&'static str, fn(&Scratch) -> PathBuf);

const CASES: [Case; 6] = [
    ("before the first commit", initialized),
    ("a first commit", first),
    (
        "a second commit that changes, adds, removes and renames",
        second,
    ),
    ("an amended commit", amended),
    ("a branch checked out and back", checked_out),
    ("a commit reset away", reset),
];

/// The reflog call for `count` entries.
fn reflog_call(count: &str) -> Vec<&str> {
    REFLOG.into_iter().chain([count]).chain(REFLOG_OF).collect()
}

/// The scenario that scripts the reflog and the paths of each commit real git gives `root`.
fn scripted(root: &Path) -> GitScenario {
    let real = GitCommand::from_command(real_git);
    let mut scenario = GitScenario::clean_on("main");
    for entry in real.reflog(root, 64).unwrap_or_default().iter().rev() {
        let files = real.commit_files(root, &entry.commit).unwrap();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let at = entry.at.trim_start_matches("HEAD@{").trim_end_matches('}');
        scenario = scenario.logged(&entry.commit, at.parse().unwrap(), &entry.subject, &files);
    }
    scenario
}

#[test]
fn the_simulator_walks_the_reflog_and_lists_each_commits_paths_as_real_git_does() {
    for (name, build) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let scenario = scripted(&root);
        let simulator = scenario.clone().install(&plant.0);
        let real = GitCommand::from_command(real_git);
        let commits: Vec<String> = real
            .reflog(&root, 64)
            .unwrap_or_default()
            .into_iter()
            .map(|entry| entry.commit)
            .chain(["HEAD".to_owned()])
            .collect();
        let files: Vec<Vec<&str>> = commits
            .iter()
            .map(|commit| COMMIT_FILES.into_iter().chain([commit.as_str()]).collect())
            .collect();
        let calls = [HEAD.to_vec(), reflog_call("64"), reflog_call("1")]
            .into_iter()
            .chain(files);
        for call in calls {
            let real = real_git()
                .arg("-C")
                .arg(&root)
                .args(&call)
                .output()
                .unwrap();
            let simulated = simulator
                .apply(&mut Command::new("git"))
                .arg("-C")
                .arg(&root)
                .args(&call)
                .output()
                .unwrap();
            assert_eq!(reply(&simulated), reply(&real), "{name}: git {call:?}");
        }
    }
}

/// The subjects of the reflog entries that record a commit made, newest first.
fn made(entries: &[Logged]) -> Vec<String> {
    entries
        .iter()
        .filter(|entry| entry.made())
        .map(|entry| entry.subject.clone())
        .collect()
}

#[test]
fn the_port_reads_the_same_reflog_and_commits_from_the_simulator_and_real_git() {
    let mut heads = Vec::new();
    for (name, build) in CASES {
        let repository = Scratch::new();
        let root = build(&repository);
        let plant = Scratch::new();
        let real = GitCommand::from_command(real_git);
        let simulator = simulated(&scripted(&root), &plant.0);
        let head = real.head(&root).unwrap();
        assert_eq!(simulator.head(&root).unwrap(), head, "{name}");
        let reflog = real.reflog(&root, 64).unwrap_or_default();
        assert_eq!(
            simulator.reflog(&root, 64).unwrap_or_default(),
            reflog,
            "{name}"
        );
        for entry in &reflog {
            let files = real.commit_files(&root, &entry.commit).unwrap();
            assert_eq!(
                simulator.commit_files(&root, &entry.commit).unwrap(),
                files,
                "{name}"
            );
        }
        heads.push((head, made(&reflog)));
    }
    assert_eq!(
        heads[0],
        (None, Vec::new()),
        "nothing before the first commit"
    );
    assert_eq!(heads[1].1, ["commit (initial): first"]);
    assert_eq!(
        heads[3].1[0], "commit (amend): second",
        "an amend is a commit made"
    );
    assert_ne!(heads[2].0, heads[3].0, "an amend checks out a new commit");
    assert_eq!(
        heads[4].1[0], "commit: other",
        "a checkout records no commit"
    );
    assert_eq!(heads[5].1[0], "commit: second", "a reset records no commit");
    assert_eq!(heads[2].1, ["commit: second", "commit (initial): first"]);
    let repository = Scratch::new();
    let root = second(&repository);
    let real = GitCommand::from_command(real_git);
    let files = real.commit_files(&root, "HEAD").unwrap();
    assert_eq!(
        files,
        [
            "README.md",
            "docs/README.md",
            "old.txt",
            "spec/tags.yaml",
            "src/lib.rs"
        ],
        "a rename is its two paths"
    );
}
