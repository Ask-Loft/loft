//! The histories the rules read, and the git simulator a test reads a branch through.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

use loft_ports::git::Git;
use plant_branch_rules::{Changelog, Commit};
use software_plant::{GitScenario, git_executable};

/// A changelog whose newest entry is that of `loft` 2.4.4.
pub const CHANGELOG: &str = "# Changelog\n\n## 2.4.4 (2026-12-01)\n";

/// The manifest of `loft-cli` at 2.4.4.
pub const MANIFEST: &str = "[package]\nname = \"loft-cli\"\nversion = \"2.4.4\"\n";

/// A commit with the id `id`, the subject `subject`, and `files`, whose parents [`line`] or the
/// test gives.
pub fn titled(id: &str, subject: &str, files: &[&str]) -> Commit {
    Commit {
        id: id.to_owned(),
        parents: Vec::new(),
        subject: subject.to_owned(),
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        changelog: None,
    }
}

/// A commit with the id `id`, the subject `id` names, and `files`.
pub fn commit(id: &str, files: &[&str]) -> Commit {
    titled(id, &format!("commit {id}"), files)
}

/// A commit with the id `id` and the parents `parents`.
pub fn with_parents(mut commit: Commit, parents: &[&str]) -> Commit {
    commit.parents = parents.iter().map(|parent| (*parent).to_owned()).collect();
    commit
}

/// A merge with the id `id` of `parents`, the first first.
pub fn merge(id: &str, parents: &[&str]) -> Commit {
    with_parents(titled(id, &format!("merge {id}"), &[]), parents)
}

/// A commit with the id `id` that changes `CHANGELOG.md` from [`CHANGELOG`] to `after` while
/// `loft` has `version`.
pub fn entry(id: &str, after: &str, version: &str) -> Commit {
    let mut commit = commit(id, &["CHANGELOG.md"]);
    commit.changelog = Some(Changelog {
        before: CHANGELOG.to_owned(),
        after: after.to_owned(),
        version: version.to_owned(),
    });
    commit
}

/// `commits` as one line from the base `b0`: each commit's parent the one before it.
pub fn line(commits: Vec<Commit>) -> Vec<Commit> {
    let mut parent = "b0".to_owned();
    commits
        .into_iter()
        .map(|commit| {
            let id = commit.id.clone();
            let commit = with_parents(commit, &[parent.as_str()]);
            parent = id;
            commit
        })
        .collect()
}

/// A fresh directory for one test, resolved on disk and removed when it is dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// A directory named for the test `name`, unique within the run.
    pub fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = env::temp_dir().join(format!(
            "plant-branch-rules-{name}-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The git simulator scripted with `scenario`, its files kept in `dir`.
pub fn simulated(scenario: &GitScenario, dir: &Path) -> Git {
    let installed = scenario.install(dir);
    Git::from_command(move || {
        let mut command = Command::new(git_executable());
        installed.apply(&mut command);
        command
    })
}
