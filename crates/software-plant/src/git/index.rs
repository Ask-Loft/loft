//! The files a commit would hold, as the git simulator answers for them from its status
//! entries: the paths staged in the index, the tracked paths changed in the working tree that
//! `git commit --all` would stage, and the tracked paths changed against `HEAD` that a commit's
//! pathspecs name. A rename is its two paths, as `--no-renames` gives it. It also lists the
//! files git ignores, which no commit holds, and the entries themselves as porcelain v2 does.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::{Entry, INDEX_LOCK, Reply, Repository, nul_ended, scope, within};

/// The calls with which Loft reads what a commit would hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndexCall {
    /// `git diff --cached --name-only --no-renames -z`
    Staged,
    /// `git diff --name-only --no-renames -z`
    Unstaged,
    /// `git diff HEAD --name-only --no-renames -z -- <pathspec>…`
    Changed,
    /// `git ls-files -z --others --ignored --exclude-standard --full-name -- <pathspec>…`
    Ignored,
}

pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(IndexCall, Vec<&'a str>)> {
    match rest {
        ["diff", "--cached", "--name-only", "--no-renames", "-z"] => {
            Some((IndexCall::Staged, Vec::new()))
        }
        ["diff", "--name-only", "--no-renames", "-z"] => Some((IndexCall::Unstaged, Vec::new())),
        [
            "diff",
            "HEAD",
            "--name-only",
            "--no-renames",
            "-z",
            "--",
            pathspecs @ ..,
        ] if !pathspecs.is_empty() => Some((IndexCall::Changed, pathspecs.to_vec())),
        [
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--full-name",
            "--",
            pathspecs @ ..,
        ] if !pathspecs.is_empty() => Some((IndexCall::Ignored, pathspecs.to_vec())),
        _ => None,
    }
}

/// The paths from the top level, sorted, each ended by a NUL, of the entries the call asks for:
/// the tracked ones whose index column marks a change for a staged call, those whose
/// working-tree column does for an unstaged one, and those whose either column does for a call
/// with pathspecs; or, for the ignored call, the files the scenario ignores. A call with
/// pathspecs gives only the paths a pathspec, read from the scenario's prefix, names. A renamed
/// entry gives its original path as well as its new one, but to the unstaged call, which gives
/// only the new path of a rename changed again.
pub(super) fn answer(call: IndexCall, pathspecs: &[&str], repository: &Repository) -> Reply {
    let scopes: Vec<String> = pathspecs
        .iter()
        .map(|pathspec| scope(&repository.prefix, pathspec))
        .collect();
    // Only the calls with pathspecs are given any, as `parse` reads them.
    let named = |path: &&str| scopes.is_empty() || scopes.iter().any(|scope| within(path, scope));
    if call == IndexCall::Ignored {
        let ignored = repository.ignored_files.iter().map(String::as_str);
        return nul_ended(ignored.filter(named).collect());
    }
    let marked = |entry: &Entry, column: usize| {
        entry
            .code
            .as_bytes()
            .get(column)
            .is_some_and(|mark| *mark != b' ')
    };
    let paths: Vec<&str> = repository
        .status
        .iter()
        .filter(|entry| entry.code != "??")
        .filter(|entry| match call {
            IndexCall::Staged => marked(entry, 0),
            IndexCall::Unstaged => marked(entry, 1),
            IndexCall::Changed | IndexCall::Ignored => marked(entry, 0) || marked(entry, 1),
        })
        // The path a rename left is a change of the index alone: the unstaged call omits it.
        .flat_map(|entry| {
            let left = entry
                .from
                .as_deref()
                .filter(|_| call != IndexCall::Unstaged);
            std::iter::once(entry.path.as_str()).chain(left)
        })
        .filter(named)
        .collect();
    nul_ended(paths)
}

/// The branch and path fields of porcelain v2 that Yard reads. Modes and object
/// ids stand in for the contents, which the scenario does not script. The paths of `ignored` are
/// left out.
pub(super) fn status(repository: &Repository, ignored: &[String]) -> Reply {
    let branch = repository.branch.as_deref().unwrap_or("(detached)");
    let mut out = format!("# branch.head {branch}\0");
    let mut entries = repository.status.iter().collect::<Vec<_>>();
    entries.sort_by_key(|e| (e.code == "??", &e.path));
    for entry in entries {
        let path = &entry.path;
        if entry.code == "??" {
            if !ignored.contains(path) {
                let _ = write!(out, "? {path}\0");
            }
        } else {
            let code = entry.code.replace(' ', ".").replace('R', "A");
            let _ = write!(out, "1 {code} N... 100644 100644 100644 0 0 {path}\0");
            if let Some(from) = &entry.from {
                let _ = write!(out, "1 D. N... 100644 000000 000000 0 0 {from}\0");
            }
        }
    }
    Reply {
        optional_lock: Some(INDEX_LOCK),
        ..Reply::ok(out)
    }
}
