//! The histories the rules read, and the git simulator a test reads a branch through.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

use loft_ports::git::Git;
use plant_branch_rules::{Commit, History};
use software_plant::{GitScenario, git_executable};

/// A changelog whose newest entry is that of `loft` 2.4.4.
pub const CHANGELOG: &str = "# Changelog\n\n## 2.4.4 (2026-12-01)\n";

/// The manifest of `loft-cli` at 2.4.4.
pub const MANIFEST: &str = "[package]\nname = \"loft-cli\"\nversion = \"2.4.4\"\n";

/// A commit with the id `id`, the subject `subject`, and `files`.
pub fn titled(id: &str, subject: &str, files: &[&str]) -> Commit {
    Commit {
        id: id.to_owned(),
        subject: subject.to_owned(),
        files: files.iter().map(|file| (*file).to_owned()).collect(),
    }
}

/// A commit with the id `id`, the subject `id` names, and `files`.
pub fn commit(id: &str, files: &[&str]) -> Commit {
    titled(id, &format!("commit {id}"), files)
}

/// A history of `commits` that leaves [`CHANGELOG`] as it was and gives `loft` 2.4.4.
pub fn history(commits: Vec<Commit>) -> History {
    History {
        commits,
        changelog_before: CHANGELOG.to_owned(),
        changelog_after: CHANGELOG.to_owned(),
        version: "2.4.4".to_owned(),
    }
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
