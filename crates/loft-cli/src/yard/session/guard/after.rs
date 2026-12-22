//! The commits a guard could not read whole before they ran (the Feature "Guard each mode"):
//! before a shell call in a tree that holds a specification, a hook keeps the newest entry of the
//! reflog of `HEAD`; after it, each commit the reflog records as made since that holds files
//! under `spec/` and files elsewhere, or files under `spec/` the spec gate, read from the tree as
//! the call leaves it, did not let through, is kept as a breach that names the commit, recorded
//! whatever the repository's level, since it is already made. A checkout, a merge or a reset
//! moves `HEAD` and makes none, and a commit that concludes a merge, a cherry-pick or a revert
//! carries work the agent did not split, so it is neither judged nor kept. In an Assembly, at any
//! station (the Feature "Follow the base"), a commit made while a rebase or a merge of its base
//! stopped before the call was still stopped, holding under `spec/` only the paths that stop may
//! bring, continues it, which no rule over a commit of `spec/` holds.

use std::path::{Path, PathBuf};

use loftspec_store::repository::{GitCommand, Logged};
use serde::{Deserialize, Serialize};
use yardlog::guards::{Action, File, Place};

use super::{Call, Judged, Subject, judge_each, open_log};
use crate::yard::session::consult::{Commit, Word, brings};

/// The most reflog entries a hook reads after a shell call, looking for the one it kept.
const WALKED: usize = 64;

/// The reflog subjects of the entries that end a rebase or a merge stopped before them.
const ENDS_STOP: [&str; 3] = ["rebase (finish)", "rebase (abort)", "commit (merge)"];

/// What a hook keeps before a shell call: the directory it watches, whether a commit was checked
/// out there, the newest reflog entry, by its commit, selector and subject, whether the guard
/// already told of the breach of the call's first commit, whether that commit concludes a
/// merge, a cherry-pick or a revert, and, where a rebase or a merge of an Assembly's base was
/// stopped there, the paths a commit that continues it may hold under `spec/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    pub dir: String,
    pub born: bool,
    pub mark: Option<[String; 3]>,
    pub told_first: bool,
    #[serde(default)]
    pub concludes: bool,
    #[serde(default)]
    pub stopped: Option<Vec<String>>,
}

/// What a hook watches of a shell call: the directory, and what git said of whether the commit
/// the call runs first concludes a merge, a cherry-pick or a revert stopped there; none where the
/// call runs no commit the guard reads, or git could not say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    pub dir: PathBuf,
    pub concluding: Option<bool>,
}

impl Watched {
    /// Whether the commit the call runs first concludes a merge, a cherry-pick or a revert.
    fn concludes(&self) -> bool {
        self.concluding == Some(true)
    }
}

/// An entry as [`Before`] keeps it.
fn mark(entry: Logged) -> [String; 3] {
    [entry.commit, entry.at, entry.subject]
}

/// What a hook does before a shell call of `commands` that runs `commit`, or none, from `dir`:
/// each rebase, merge and pull the call runs, which may bring an Assembly's base in, with the
/// commit; else the commit to judge before it runs, where the guard reads any of it; else the
/// call itself, which a pause holds unless it only reads Yard Log or resumes the Assembly; and the
/// directory to watch, since a call may make commits the guard does not read whole: one in a
/// script, a second commit after the first, or one whose files a `git add` of the same call
/// stages; and pathspecs read from a file or an amend, which leave nothing read. A commit that
/// concludes a merge, a cherry-pick or a revert is not judged.
pub fn shell_call(
    commit: Option<Commit>,
    commands: &[Vec<Word>],
    dir: &Path,
) -> (Option<Call>, Watched) {
    let watched = commit
        .as_ref()
        .map_or_else(|| dir.to_owned(), |commit| PathBuf::from(&commit.dir));
    let concluding =
        (commit.as_ref()).and_then(|_| GitCommand::default().concluding(&watched).ok());
    let watched = Watched {
        dir: watched,
        concluding,
    };
    // A commit that concludes a stop is judged whatever it holds, even where that cannot be read.
    let commit = if watched.concludes() {
        commit.map(Call::Concludes)
    } else {
        commit.filter(|commit| !commit.unread).map(Call::Commit)
    };
    let brought = brings(commands, &dir.display().to_string());
    let call = if brought.is_empty() {
        commit.or_else(|| (!super::reads_or_resumes(commands)).then_some(Call::Tool))
    } else {
        Some(Call::Follow(
            brought,
            Box::new(commit.unwrap_or(Call::Tool)),
        ))
    };
    (call, watched)
}

/// What `before` keeps of the commits checked out in `watched` before a shell call that no
/// breach stopped; none where the guard refused the call, where no tree at or above `watched`
/// holds a specification, or outside a repository. A stopped rebase or merge is looked for only
/// where the worktree holds `.yard/`, since only an Assembly's Yard Log reads it after the call.
pub fn before(judged: Option<&Judged>, watched: &Watched) -> Option<Before> {
    if judged.is_some_and(Judged::refuses) {
        return None;
    }
    let dir = &watched.dir;
    crate::yard::session::spec_state::holding_spec(dir)?;
    let git = GitCommand::default();
    let born = git.head(dir).ok()?.is_some();
    let mark = if born {
        git.reflog(dir, 1).ok()?.into_iter().next().map(mark)
    } else {
        None
    };
    let stopped = (born && super::holds_yard(dir))
        .then(|| super::stop::continued_at(dir))
        .flatten();
    Some(Before {
        dir: dir.display().to_string(),
        born,
        mark,
        // The commit read before the call is its first, and its breach was kept already.
        told_first: judged.is_some(),
        concludes: watched.concludes(),
        stopped,
    })
}

/// The commits the reflog records as made since `before`, oldest first, each with whether it was
/// made while a rebase or a merge stopped before the call was still stopped: those of the entries
/// above the one kept, or, where no commit was checked out, those of the newest entries down to
/// the branch's first commit, since an orphan branch keeps the reflog of the others, and none
/// older than an entry that records no commit, such as a checkout; none where the kept entry is
/// not among the newest read, where none was kept though a commit was checked out, or where
/// still none is.
fn made_since(git: &GitCommand, before: &Before) -> Vec<(String, bool)> {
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
            if !matches!(git.head(Path::new(&before.dir)), Ok(Some(_))) {
                return Vec::new();
            }
            let mut made = 0;
            for entry in &entries {
                if !entry.made() {
                    break;
                }
                made += 1;
                if entry.subject.starts_with("commit (initial)") {
                    break;
                }
            }
            &entries[..made]
        }
        None => return Vec::new(),
    };
    let mut stopped = before.stopped.is_some();
    let mut made = Vec::new();
    for entry in since.iter().rev() {
        if entry.made() && !concludes(entry) {
            made.push((entry.commit.clone(), stopped));
        }
        stopped &= !ENDS_STOP.iter().any(|end| entry.subject.starts_with(end));
    }
    made
}

/// Whether `entry` records a commit that concludes a merge or a cherry-pick, which carries
/// another branch's work.
fn concludes(entry: &Logged) -> bool {
    ["commit (merge)", "commit (cherry-pick)"]
        .iter()
        .any(|subject| entry.subject.starts_with(subject))
}

/// The breaches of the commits a call of `subject`'s agent made since `before`, oldest first,
/// each naming its commit, in a tree whose Yard Log is open: one for each that holds files under
/// `spec/` and files elsewhere, and one for each of `spec/` alone that the spec gate did not let
/// through; none for one an Assembly's agent made while a stopped rebase or merge of its base
/// held, which holds under `spec/` only the paths that stop may bring.
pub fn after(subject: Subject, before: &Before) -> Vec<Judged> {
    let git = GitCommand::default();
    let dir = Path::new(&before.dir);
    let skipped = usize::from(before.told_first || before.concludes);
    let made: Vec<(String, bool, Action)> = made_since(&git, before)
        .into_iter()
        .skip(skipped)
        .filter_map(|(commit, stopped)| {
            let paths = git.commit_files(dir, &commit).ok()?;
            let action = Action::Commit {
                files: paths.iter().map(|path| File::relative(path)).collect(),
                left_behind: Vec::new(),
                ignored: Vec::new(),
            };
            (!action.inert()).then_some((commit, stopped, action))
        })
        .collect();
    if made.is_empty() {
        return Vec::new();
    }
    let Some((log, root)) = open_log(None, subject.agent, dir) else {
        return Vec::new();
    };
    let brought = before.stopped.as_deref().unwrap_or_default();
    let continues = |action: &Action| {
        let Action::Commit { files, .. } = action else {
            return false;
        };
        (files.iter().filter(|file| file.place() == Place::Spec))
            .all(|file| (file.path.as_ref()).is_some_and(|path| brought.contains(path)))
    };
    let (commits, actions): (Vec<String>, Vec<Action>) = (made.into_iter())
        .filter(|(_, stopped, action)| !(*stopped && continues(action)))
        .map(|(commit, _, action)| (commit, action))
        .unzip();
    judge_each(subject, (&log, &root), &actions, false)
        .into_iter()
        .map(|(at, judged)| Judged {
            commit: Some(commits[at].clone()),
            ..judged
        })
        .collect()
}
