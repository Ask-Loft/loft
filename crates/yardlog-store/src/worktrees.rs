//! The worktrees of the repository, among which the Yard Log of a wave's parent is looked for.

use std::path::{Path, PathBuf};

use crate::YardStoreError;
use crate::git::YardGit;

/// The repository's worktrees, each as `worktree <path>`, `HEAD <commit>` and `branch <ref>` or
/// `detached`, ended by a blank line.
pub const WORKTREE_LIST: [&str; 3] = ["worktree", "list", "--porcelain"];

/// A worktree of the repository: its top, and the branch it is on, none on a detached HEAD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub tree: PathBuf,
    pub branch: Option<String>,
}

impl YardGit {
    /// The repository's worktrees, the main one first.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn worktrees(&self, dir: &Path) -> Result<Vec<Worktree>, YardStoreError> {
        let printed = self.printed(dir, &WORKTREE_LIST)?;
        Ok(printed
            .split("\n\n")
            .filter_map(|entry| {
                let mut lines = entry.lines();
                let path = lines.next()?.strip_prefix("worktree ")?;
                let branch = lines.find_map(|line| line.strip_prefix("branch refs/heads/"));
                Some(Worktree {
                    tree: PathBuf::from(path),
                    branch: branch.map(str::to_owned),
                })
            })
            .collect())
    }
}
