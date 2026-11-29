//! The commits a guard could not read whole before they ran (the Feature "Guard each mode"):
//! before a shell call in a tree that holds a specification, a hook keeps the newest entry of the
//! reflog of `HEAD`; after it, each commit the reflog records as made since that holds files
//! under `spec/` and files elsewhere, or files under `spec/` the spec gate, read from the tree as
//! the call leaves it, did not let through, is kept as a breach that names the commit, recorded
//! whatever the repository's level, since it is already made. A checkout, a merge or a reset
//! moves `HEAD` and makes none.

use std::path::{Path, PathBuf};

use loftspec_store::repository::{GitCommand, Logged};
use serde::{Deserialize, Serialize};
use yardlog::Agent;
use yardlog::guards::{self, Action, Facts, File, Gate, Place, Response};

use super::{Call, Judged, facts, level, open_log, replay};
use crate::yard::consult::Commit;

/// The most reflog entries a hook reads after a shell call, looking for the one it kept.
const WALKED: usize = 64;

/// What a hook keeps before a shell call: the directory it watches, whether a commit was checked
/// out there, the newest reflog entry, by its commit, selector and subject, and whether the
/// guard already told of the breach of the call's first commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    pub dir: String,
    pub born: bool,
    pub mark: Option<[String; 3]>,
    pub told_first: bool,
}

/// An entry as [`Before`] keeps it.
fn mark(entry: Logged) -> [String; 3] {
    [entry.commit, entry.at, entry.subject]
}

/// What a hook does before a shell call that runs `commit`, or none, from `dir`: the commit to
/// judge before it runs, where the guard reads any of it, and the directory to watch, since a
/// call may make commits the guard does not read whole: one in a script, a second commit after
/// the first, or one whose files a `git add` of the same call stages; and pathspecs read from a
/// file or an amend, which leave nothing read.
pub fn shell_call(commit: Option<Commit>, dir: &Path) -> (Option<Call>, PathBuf) {
    let watched = commit
        .as_ref()
        .map_or_else(|| dir.to_owned(), |commit| PathBuf::from(&commit.dir));
    let call = commit
        .filter(|commit| !commit.from_file && !commit.amend)
        .map(Call::Commit);
    (call, watched)
}

/// What `before` keeps of the commits checked out in `watched` before a shell call that no
/// breach stopped; none where the guard refused the call, where no tree at or above `watched`
/// holds a specification, or outside a repository.
pub fn before(judged: Option<&Judged>, watched: &Path) -> Option<Before> {
    if judged.is_some_and(|judged| judged.response() == Response::Refuse) {
        return None;
    }
    crate::yard::spec_state::holding_spec(watched)?;
    let git = GitCommand::default();
    let born = git.head(watched).ok()?.is_some();
    let mark = if born {
        git.reflog(watched, 1).ok()?.into_iter().next().map(mark)
    } else {
        None
    };
    Some(Before {
        dir: watched.display().to_string(),
        born,
        mark,
        // The commit read before the call is its first, and its breach was kept already.
        told_first: judged.is_some(),
    })
}

/// The commits the reflog records as made since `before`, oldest first: those of the entries
/// above the one kept, or, where no commit was checked out, those down to the newest first
/// commit of a branch, since an orphan branch keeps the reflog of the others; none where the
/// kept entry is not among the newest read, or where none was kept though a commit was checked
/// out.
fn made_since(git: &GitCommand, before: &Before) -> Vec<String> {
    let entries = git
        .reflog(Path::new(&before.dir), WALKED)
        .unwrap_or_default();
    let since = match &before.mark {
        Some(kept) => match entries
            .iter()
            .position(|entry| mark(entry.clone()) == *kept)
        {
            Some(newer) => &entries[..newer],
            None => return Vec::new(),
        },
        None if !before.born => {
            match entries
                .iter()
                .position(|entry| entry.subject.starts_with("commit (initial)"))
            {
                Some(first) => &entries[..=first],
                None => return Vec::new(),
            }
        }
        None => return Vec::new(),
    };
    since
        .iter()
        .rev()
        .filter(|entry| entry.made())
        .map(|entry| entry.commit.clone())
        .collect()
}

/// The breaches of the commits `agent`'s call made since `before`, oldest first, each naming its
/// commit, in a tree whose Yard Log is open: one for each that holds files under `spec/` and
/// files elsewhere, and one for each of `spec/` alone that the spec gate did not let through.
pub fn after(agent: &Agent, before: &Before) -> Vec<Judged> {
    let git = GitCommand::default();
    let dir = Path::new(&before.dir);
    let skipped = usize::from(before.told_first);
    let commits: Vec<(String, Action)> = made_since(&git, before)
        .into_iter()
        .skip(skipped)
        .filter_map(|commit| {
            let paths = git.commit_files(dir, &commit).ok()?;
            let action = Action::Commit {
                files: paths.iter().map(|path| File::relative(path)).collect(),
                left_behind: Vec::new(),
                ignored: Vec::new(),
            };
            (!action.inert()).then_some((commit, action))
        })
        .collect();
    if commits.is_empty() {
        return Vec::new();
    }
    let Some((log, root)) = open_log(None, agent, dir) else {
        return Vec::new();
    };
    // Only a commit of `spec/` alone waits on the gate; one that mixes breaks its rule whatever
    // the gate says, so the tree is read only for the first.
    let spec_alone = commits.iter().any(|(_, action)| {
        matches!(action, Action::Commit { files, .. }
            if files.iter().all(|file| file.place() != Place::Elsewhere))
    });
    let gate = if spec_alone {
        let read = facts::Read {
            root: true,
            checks: true,
        };
        facts::gate(&log, &root, read)
    } else {
        Gate::default()
    };
    let facts = Facts {
        gate,
        ..Facts::default()
    };
    let mode = replay(agent, &log).mode;
    let (level, _) = level(&root);
    commits
        .into_iter()
        .filter_map(|(commit, action)| {
            Some(Judged {
                breach: guards::judge(mode, &action, facts)?,
                level,
                made: true,
                commit: Some(commit),
            })
        })
        .collect()
}
