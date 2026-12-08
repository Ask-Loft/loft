//! The git contract for the calls the quality gate makes to read a branch's changed paths: each
//! scenario builds a history with real git in a scratch repository and scripts the simulator
//! with the same state, and the gate must read the same paths, or refuse alike, through both.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use loft_ports::git::Git;
use plant_quality_gate::changes::{Refusal, changed_paths};
use software_plant::real_git::{real_git, setup_git};
use software_plant::{GitScenario, git_executable};

/// A fresh directory for one scenario, resolved on disk.
fn scratch(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!(
        "plant-quality-gate-contract-{name}-{}",
        process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Runs a setup command of real git in `dir`.
fn git(dir: &Path, args: &[&str]) {
    let status = setup_git().arg("-C").arg(dir).args(args).status().unwrap();
    assert!(status.success(), "git {args:?}");
}

fn put(dir: &Path, path: &str, text: &str) {
    let file = dir.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// What real git prints for `args` in `dir`.
fn stdout(dir: &Path, args: &[&str]) -> Vec<u8> {
    real_git()
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
        .stdout
}

fn real() -> Git {
    Git::from_command(real_git)
}

/// The git simulator scripted with `scenario`, its files kept in `dir`.
fn simulated(scenario: &GitScenario, dir: &Path) -> Git {
    let installed = scenario.install(dir);
    Git::from_command(move || {
        let mut command = Command::new(git_executable());
        installed.apply(&mut command);
        command
    })
}

/// A repository on `feature`, which left `develop` and, in commits, changed, added, removed and
/// renamed files, then changed one again in the working tree and added a file it has not
/// committed. Gives the merge base.
fn history(root: &Path) -> String {
    put(root, "a.txt", "a\n");
    put(root, "old.txt", "old\n");
    put(root, "crates/x/src/lib.rs", "// one\n");
    git(root, &["init", "--quiet", "-b", "develop"]);
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "start"]);
    let base = String::from_utf8(stdout(root, &["rev-parse", "HEAD"])).unwrap();
    git(root, &["checkout", "--quiet", "-b", "feature"]);
    put(root, "crates/x/src/lib.rs", "// two\n");
    git(root, &["mv", "old.txt", "moved.txt"]);
    git(root, &["rm", "--quiet", "a.txt"]);
    put(root, "b.txt", "b\n");
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "feature"]);
    put(root, "crates/x/src/lib.rs", "// three\n");
    put(root, "new.md", "new\n");
    base.trim().to_owned()
}

/// The simulator's scenario for the same history.
fn scripted(base: &str) -> GitScenario {
    GitScenario::clean_on("feature")
        .base("develop", base)
        .changed_since(
            "develop",
            &[
                "a.txt",
                "b.txt",
                "crates/x/src/lib.rs",
                "moved.txt",
                "old.txt",
            ],
        )
        .with(" M", "crates/x/src/lib.rs")
        .with("??", "new.md")
}

#[test]
fn real_git_and_the_simulator_give_the_quality_gate_the_same_changed_paths() {
    let dir = scratch("paths");
    let root = dir.join("repository");
    fs::create_dir_all(&root).unwrap();
    let base = history(&root);
    let through_git: BTreeSet<String> = changed_paths(&real(), &root, "develop").unwrap();
    let simulator = simulated(&scripted(&base), &dir);
    assert_eq!(
        changed_paths(&simulator, &root, "develop").unwrap(),
        through_git
    );
    let diff = [
        "diff",
        "--name-only",
        "--no-renames",
        "-z",
        base.as_str(),
        "HEAD",
    ];
    let simulated_diff = simulator.run(&root, &diff).unwrap().stdout;
    assert_eq!(
        simulated_diff,
        stdout(&root, &diff),
        "the diff call, byte for byte"
    );
}

#[test]
fn real_git_and_the_simulator_refuse_an_unknown_base_and_a_base_with_no_common_ancestor_alike() {
    let dir = scratch("refusals");
    let root = dir.join("repository");
    fs::create_dir_all(&root).unwrap();
    let base = history(&root);
    git(&root, &["checkout", "--quiet", "--orphan", "orphan"]);
    git(&root, &["commit", "--quiet", "-m", "orphan"]);
    git(&root, &["checkout", "--quiet", "feature"]);
    let simulator = simulated(&scripted(&base).unrelated("orphan"), &dir);
    for (base, refusal) in [
        ("nosuch", Refusal::UnknownBase("nosuch".to_owned())),
        ("orphan", Refusal::NoCommonAncestor("orphan".to_owned())),
    ] {
        assert_eq!(changed_paths(&real(), &root, base), Err(refusal.clone()));
        assert_eq!(changed_paths(&simulator, &root, base), Err(refusal));
    }
}

#[test]
fn real_git_and_the_simulator_refuse_a_directory_outside_any_repository_alike() {
    let dir = scratch("outside");
    let outside = dir.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let simulator = simulated(&GitScenario::outside_repository(), &dir);
    assert_eq!(
        changed_paths(&real(), &outside, "develop"),
        Err(Refusal::NoRepository)
    );
    assert_eq!(
        changed_paths(&simulator, &outside, "develop"),
        Err(Refusal::NoRepository)
    );
}
