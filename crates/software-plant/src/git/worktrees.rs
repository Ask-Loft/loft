//! The repository's worktrees, as the git simulator scripts and lists them.

use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Repository;
use super::place::top_level;

/// A worktree of the repository, as `git worktree list` names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Worktree {
    pub path: String,
    /// The commit its HEAD names: all zeros before the first commit.
    pub head: String,
    /// Its branch, or none on a detached HEAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// What `worktree list --porcelain` prints: each worktree's path, HEAD and branch, each ended by
/// a blank line, of those the scenario lists as `worktrees`; where it lists none, the worktree the
/// call runs in.
pub(super) fn listed(repository: &Repository, worktrees: &[Worktree], dir: &Path) -> String {
    let own = || Worktree {
        path: top_level(repository, dir),
        head: repository
            .head
            .commit
            .clone()
            .unwrap_or_else(|| "0".repeat(40)),
        branch: repository.branch.clone(),
    };
    let listed = if worktrees.is_empty() {
        vec![own()]
    } else {
        worktrees.to_vec()
    };
    let mut printed = String::new();
    for worktree in &listed {
        let _ = writeln!(
            printed,
            "worktree {}\nHEAD {}",
            worktree.path, worktree.head
        );
        match &worktree.branch {
            Some(branch) => {
                let _ = writeln!(printed, "branch refs/heads/{branch}");
            }
            None => printed.push_str("detached\n"),
        }
        printed.push('\n');
    }
    printed
}

/// The branch the worktree that holds `dir` is on: the one the scenario gives that worktree where
/// it lists it among `worktrees`, else the repository's.
pub(super) fn branch<'a>(
    repository: &'a Repository,
    worktrees: &'a [Worktree],
    dir: &Path,
) -> Option<&'a str> {
    let top = top_level(repository, dir);
    let is_top = |listed: &&Worktree| {
        let path = Path::new(&listed.path);
        path.canonicalize()
            .is_ok_and(|path| path == Path::new(&top))
    };
    match worktrees.iter().find(is_top) {
        Some(worktree) => worktree.branch.as_deref(),
        None => repository.branch.as_deref(),
    }
}
