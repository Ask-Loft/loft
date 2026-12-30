//! The branch that `symbolic-ref` prints from a directory, as the git simulator answers it: the
//! branch of the worktree that holds the directory, as real git prints it in each linked worktree.

use std::path::Path;

use super::yard::directory;
use super::{Reply, Repository};

/// What `symbolic-ref --quiet --short HEAD` answers from the directory the call `args` runs in:
/// the branch of the worktree that holds it, or a failure that prints nothing on a detached HEAD.
pub(super) fn current_branch(repository: &Repository, args: &[String]) -> Reply {
    match branch_in(repository, &directory(args)) {
        Some(branch) => Reply::ok(format!("{branch}\n")),
        None => Reply::fail(1, ""),
    }
}

/// The branch the worktree that holds `dir` is on: that of the listed worktree that holds it, the
/// innermost where several do, else the repository's own; none on a detached HEAD.
fn branch_in<'a>(repository: &'a Repository, dir: &Path) -> Option<&'a str> {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    let holding = (repository.yard.worktrees.iter())
        .filter(|worktree| dir.starts_with(&worktree.path))
        .max_by_key(|worktree| worktree.path.len());
    match holding {
        Some(worktree) => worktree.branch.as_deref(),
        None => repository.branch.as_deref(),
    }
}
