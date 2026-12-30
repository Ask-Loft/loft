//! Where a call of git runs, as the git simulator tells it: its directory, and the top of the
//! worktree that directory lies in.

use std::path::{Path, PathBuf};

use super::Repository;

/// The directory a call runs in: the last `-C` it names, or the current directory.
pub(super) fn directory(args: &[String]) -> PathBuf {
    let named = args
        .windows(2)
        .filter(|pair| pair[0] == "-C")
        .map(|pair| PathBuf::from(&pair[1]))
        .next_back();
    named.unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// What `rev-parse --show-toplevel` prints from `dir`: the top of the worktree, resolved on disk.
pub(super) fn top_level(repository: &Repository, dir: &Path) -> String {
    let mut top = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    for _ in 0..repository.prefix.matches('/').count() {
        top.pop();
    }
    top.display().to_string()
}
