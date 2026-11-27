//! The files a commit would hold, as the git simulator answers for them from its status
//! entries: the paths staged in the index, and the tracked paths changed in the working tree
//! that `git commit --all` would stage.

use serde::{Deserialize, Serialize};

use super::{Reply, Repository};

/// The calls with which Loft reads what a commit would hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndexCall {
    /// `git diff --cached --name-only -z`
    Staged,
    /// `git diff --name-only -z`
    Unstaged,
}

pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(IndexCall, Vec<&'a str>)> {
    match rest {
        ["diff", "--cached", "--name-only", "-z"] => Some((IndexCall::Staged, Vec::new())),
        ["diff", "--name-only", "-z"] => Some((IndexCall::Unstaged, Vec::new())),
        _ => None,
    }
}

/// The paths from the top level, sorted, each ended by a NUL: those whose index column the
/// status entries mark for a staged call, those whose working-tree column marks a tracked change
/// for an unstaged one.
pub(super) fn answer(call: IndexCall, repository: &Repository) -> Reply {
    let column = match call {
        IndexCall::Staged => 0,
        IndexCall::Unstaged => 1,
    };
    let mut paths: Vec<&str> = repository
        .status
        .iter()
        .filter(|entry| entry.code != "??")
        .filter(|entry| {
            entry
                .code
                .as_bytes()
                .get(column)
                .is_some_and(|mark| *mark != b' ')
        })
        .map(|entry| entry.path.as_str())
        .collect();
    paths.sort_unstable();
    let mut out = Vec::new();
    for path in paths {
        out.extend_from_slice(path.as_bytes());
        out.push(0);
    }
    Reply::ok(out)
}
