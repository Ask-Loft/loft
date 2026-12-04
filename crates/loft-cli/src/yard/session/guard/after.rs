//! The commits a guard could not read whole before they ran (the Feature "Guard each mode"):
//! before a shell call in a tree that holds a specification, a hook keeps the newest entry of the
//! reflog of `HEAD`; after it, each commit the reflog records as made since that holds files
//! under `spec/` and files elsewhere, or files under `spec/` the spec gate, read from the tree as
//! the call leaves it, did not let through, is kept as a breach that names the commit, recorded
//! whatever the repository's level, since it is already made. A checkout, a merge or a reset
//! moves `HEAD` and makes none, and a commit that concludes a merge, a cherry-pick or a revert
//! carries work the agent did not split, so it is neither judged nor kept.

use std::path::{Path, PathBuf};

use loftspec_store::repository::{GitCommand, Logged};
use serde::{Deserialize, Serialize};
use yardlog::Agent;
use yardlog::guards::{Action, File};
use yardlog::strictness::Response;

use super::{Call, Judged, judge_each, open_log};
use crate::yard::session::consult::{Commit, Word};

/// The most reflog entries a hook reads after a shell call, looking for the one it kept.
const WALKED: usize = 64;

/// What a hook keeps before a shell call: the directory it watches, whether a commit was checked
/// out there, the newest reflog entry, by its commit, selector and subject, whether the guard
/// already told of the breach of the call's first commit, and whether that commit concludes a
/// merge, a cherry-pick or a revert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    pub dir: String,
    pub born: bool,
    pub mark: Option<[String; 3]>,
    pub told_first: bool,
    #[serde(default)]
    pub concludes: bool,
}

/// What a hook watches of a shell call: the directory, and whether the commit the call runs
/// first concludes a merge, a cherry-pick or a revert stopped there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    pub dir: PathBuf,
    pub concludes: bool,
}

/// An entry as [`Before`] keeps it.
fn mark(entry: Logged) -> [String; 3] {
    [entry.commit, entry.at, entry.subject]
}

/// What a hook does before a shell call of `commands` that runs `commit`, or none, from `dir`:
/// the commit to judge before it runs, where the guard reads any of it, else the call itself,
/// which a pause holds unless it only reads Yard Log or resumes the Assembly; and the directory
/// to watch, since a call may make commits the guard does not read whole: one in a script, a
/// second commit after the first, or one whose files a `git add` of the same call stages; and
/// pathspecs read from a file or an amend, which leave nothing read. A commit that concludes a
/// merge, a cherry-pick or a revert is not judged.
pub fn shell_call(
    commit: Option<Commit>,
    commands: &[Vec<Word>],
    dir: &Path,
) -> (Option<Call>, Watched) {
    let watched = commit
        .as_ref()
        .map_or_else(|| dir.to_owned(), |commit| PathBuf::from(&commit.dir));
    let concludes = commit.is_some() && GitCommand::default().concluding(&watched).unwrap_or(false);
    let call = commit
        .filter(|commit| !commit.unread && !concludes)
        .map(Call::Commit)
        .or_else(|| (!super::reads_or_resumes(commands)).then_some(Call::Tool));
    (
        call,
        Watched {
            dir: watched,
            concludes,
        },
    )
}

/// What `before` keeps of the commits checked out in `watched` before a shell call that no
/// breach stopped; none where the guard refused the call, where no tree at or above `watched`
/// holds a specification, or outside a repository.
pub fn before(judged: Option<&Judged>, watched: &Watched) -> Option<Before> {
    if judged.is_some_and(|judged| judged.response() == Response::Refuse) {
        return None;
    }
    let Watched {
        dir: watched,
        concludes,
    } = watched;
    crate::yard::session::spec_state::holding_spec(watched)?;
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
        concludes: *concludes,
    })
}

/// The commits the reflog records as made since `before`, oldest first: those of the entries
/// above the one kept, or, where no commit was checked out, those of the newest entries down to
/// the branch's first commit, since an orphan branch keeps the reflog of the others, and none
/// older than an entry that records no commit, such as a checkout; none where the kept entry is
/// not among the newest read, where none was kept though a commit was checked out, or where
/// still none is.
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
    since
        .iter()
        .rev()
        .filter(|entry| entry.made() && !concludes(entry))
        .map(|entry| entry.commit.clone())
        .collect()
}

/// Whether `entry` records a commit that concludes a merge or a cherry-pick, which carries
/// another branch's work.
fn concludes(entry: &Logged) -> bool {
    ["commit (merge)", "commit (cherry-pick)"]
        .iter()
        .any(|subject| entry.subject.starts_with(subject))
}

/// The breaches of the commits `agent`'s call made since `before`, oldest first, each naming its
/// commit, in a tree whose Yard Log is open: one for each that holds files under `spec/` and
/// files elsewhere, and one for each of `spec/` alone that the spec gate did not let through.
pub fn after(agent: &Agent, before: &Before) -> Vec<Judged> {
    let git = GitCommand::default();
    let dir = Path::new(&before.dir);
    let skipped = usize::from(before.told_first || before.concludes);
    let (commits, actions): (Vec<String>, Vec<Action>) = made_since(&git, before)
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
        .unzip();
    if actions.is_empty() {
        return Vec::new();
    }
    let Some((log, root)) = open_log(None, agent, dir) else {
        return Vec::new();
    };
    judge_each(agent, (&log, &root), &actions, false)
        .into_iter()
        .map(|(at, judged)| Judged {
            commit: Some(commits[at].clone()),
            ..judged
        })
        .collect()
}
