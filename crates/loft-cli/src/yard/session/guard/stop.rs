//! What a guard reads of a rebase or a merge stopped in an Assembly's tree (the Feature "Follow the
//! base"). One that brings the Assembly's base, as git last fetched it, lifts at any station the
//! Assembly's rule from an edit of the files under `spec/` git holds as unmerged, the rule of
//! `spec` from an edit of the files elsewhere git holds as unmerged or the stop changes against the
//! commit checked out, and of new files beside those, and every rule over a commit
//! of `spec/` from a commit that holds under `spec/` only the paths the stop may bring, which
//! continues it: those git holds as unmerged and, for a rebase, those of the commit it replays,
//! which git holds as merged once their resolution is staged. It brings the base where the
//! commit it brings, the one a merge merges or the one a rebase replays the branch onto, is held by
//! the base and was not by the branch before it. A stop that brings no base, a merge of another
//! branch, a cherry-pick or a revert, lifts nothing, and the commit that concludes it is held to
//! the Assembly's rule over `spec/` past Specify.

use std::path::Path;

use loftspec_store::repository::{Bringing, Committing, GitCommand};
use yardlog::YardLog;
use yardlog::guards::{self, Action, File, Place, Stop};
use yardlog::log::Root;
use yardlog_store::git::YardGit;

use super::root_at;
use crate::yard::session::consult::Commit;

/// A rebase or a merge that brings an Assembly's base into its branch, stopped in its tree.
pub(super) struct BaseStop {
    unmerged: Vec<String>,
    continued: Vec<String>,
    changed: Vec<String>,
}

impl BaseStop {
    /// The stop as the guards' facts give it.
    pub(super) fn facts(&self) -> Stop<'_> {
        Stop {
            unmerged: &self.unmerged,
            continued: &self.continued,
            changed: &self.changed,
        }
    }
}

/// The rebase or the merge that brings the base into the branch of the Assembly whose Yard Log's
/// root is `root`, stopped in its worktree whose top is `tree`, at any station: with the paths of
/// the commit a rebase replays where `commits` says a commit is judged. None for a plain Yard Log
/// or a shipped Assembly, where nothing is stopped, where the stop brings no base, or where git
/// cannot tell.
fn base_stop(root: &Root, tree: &Path, commits: bool) -> Option<BaseStop> {
    let stop = GitCommand::default()
        .stopped_bringing(tree)
        .ok()
        .flatten()?;
    of_the_base(root, tree, stop, commits)
}

/// `stop`, stopped in the worktree whose top is `tree`, where it brings the base of the Assembly
/// whose Yard Log's root is `root`: the commit it brings is held by the base as git last fetched
/// it, and was not by the branch before it.
fn of_the_base(root: &Root, tree: &Path, stop: Bringing, commits: bool) -> Option<BaseStop> {
    (root.assembly.as_deref()).filter(|assembly| !assembly.merge_recorded())?;
    let git = YardGit::default();
    let fetched = git.fetched_base(tree, &root.base).ok()?;
    let holds = |of: &str| git.holds_commit(tree, &stop.brings, of).ok();
    if !holds(&fetched)? || holds(&stop.from)? {
        return None;
    }
    // Where git cannot give the paths of the commit a rebase replays, the unmerged ones alone are.
    let mut continued = stop.unmerged.clone();
    if commits && let Some(replays) = &stop.replays {
        let replayed = GitCommand::default().commit_files(tree, replays);
        continued.extend(replayed.unwrap_or_default());
    }
    Some(BaseStop {
        unmerged: stop.unmerged,
        continued,
        changed: Vec::new(),
    })
}

/// The paths outside `spec/` the stop in the worktree whose top is `root` carries for `actions`:
/// those git's index changes against the commit checked out, and each new file an edit of
/// `actions` writes in a folder that holds one of them. Git is asked only where an edit of
/// `actions` writes a file outside `spec/`, the only action these paths bear on.
fn changed(root: &Path, actions: &[Action]) -> Vec<String> {
    let edited = actions.iter().filter_map(|action| match action {
        Action::Edit(files) => Some(files),
        _ => None,
    });
    let elsewhere: Vec<&File> = (edited.flatten())
        .filter(|file| file.place() == Place::Elsewhere)
        .collect();
    if elsewhere.is_empty() {
        return Vec::new();
    }
    // With no pathspecs, a commit holds what the index changes against the commit checked out.
    let staged = GitCommand::default().committed(root, &Committing::default());
    let mut changed = staged.unwrap_or_default();
    let folder = |path: &str| Path::new(path).parent().map(Path::to_owned);
    let beside: Vec<String> = (elsewhere.into_iter())
        .filter_map(|file| file.path.clone())
        .filter(|path| !root.join(path).exists())
        .filter(|path| changed.iter().any(|each| folder(each) == folder(path)))
        .collect();
    changed.extend(beside);
    changed
}

/// The rebase or the merge of the base stopped in the worktree whose top is `root`, of the
/// Assembly Yard Log `log` holds, where one of `actions` changes `spec/`, or, for an agent in
/// `spec`, as `spec` says, edits a file elsewhere in the tree, which the stop may hold as unmerged.
/// None otherwise.
pub(super) fn stopped(
    log: &YardLog,
    root: &Path,
    actions: &[Action],
    spec: bool,
) -> Option<BaseStop> {
    let read = |file: &File, edit: bool| match file.place() {
        Place::Spec => true,
        Place::Elsewhere => edit && spec,
        Place::Neither | Place::Outside => false,
    };
    let asks = actions.iter().any(|action| match action {
        Action::Edit(files) => files.iter().any(|file| read(file, true)),
        Action::Commit { files, .. } => files.iter().any(|file| read(file, false)),
        _ => false,
    });
    if !asks {
        return None;
    }
    let commits = (actions.iter()).any(|action| matches!(action, Action::Commit { .. }));
    let mut stop = base_stop(&log.root, root, commits)?;
    if spec {
        stop.changed = changed(root, actions);
    }
    Some(stop)
}

/// Whether a rebase or a merge of the base is stopped in the worktree whose top is `root`, of the
/// Assembly Yard Log `log` holds, at a station other than Specify; `stopped` where the caller read
/// it already. There the guards let through no edit under `spec/` but of a file git holds as
/// unmerged, so that an agent whose events leave it in `spec` is in it by resolving the stop alone,
/// which holds none of its other edits and keeps none of its turns going. At Specify, where `spec`
/// is the agent's own work, the stop lifts only the rule of `spec` over the files elsewhere git
/// holds as unmerged.
pub(super) fn resolving(log: &YardLog, root: &Path, stopped: Option<&BaseStop>) -> bool {
    guards::past_specify(log.assembly()).is_some()
        && (stopped.is_some() || base_stop(&log.root, root, false).is_some())
}

/// The paths a commit made in the worktree at `dir` may hold under `spec/` while a rebase or a
/// merge of its Assembly's base stays stopped there, which continues it; none where none is. git
/// is asked first whether anything is stopped, and the worktree is located only where it is.
pub(super) fn continued_at(dir: &Path) -> Option<Vec<String>> {
    let stop = GitCommand::default().stopped_bringing(dir).ok().flatten()?;
    let (branch, root) = root_at(dir)?;
    of_the_base(&root, branch.tree(), stop, true).map(|stop| stop.continued)
}

/// The action of `commit`, which concludes a merge, a cherry-pick or a revert stopped in the
/// worktree whose top is `root`, of the Assembly Yard Log `log` holds: such a commit carries work
/// the agent did not split, so only the Assembly's rule over `spec/` past Specify holds it, and not
/// where it continues a rebase or a merge of the base. It holds the files git would commit, or,
/// where they cannot be read before it runs, `spec/` itself wherever `spec/` holds a change or git
/// cannot tell, so that the rule holds it. None where no rule over `spec/` can, and the caller then
/// judges the commit as any tool call, which only a pause holds.
pub(super) fn concluded(log: &YardLog, root: &Path, commit: &Commit) -> Option<Action> {
    guards::past_specify(log.assembly())?;
    if base_stop(&log.root, root, false).is_some() {
        return None;
    }
    let dir = Path::new(&commit.dir);
    let files = if commit.unread {
        if super::spec_clean(root) {
            return None;
        }
        vec![File::relative("spec/")]
    } else {
        let held = GitCommand::default().held(dir, &commit.committing).ok()?;
        held.paths.iter().map(|path| File::relative(path)).collect()
    };
    Some(Action::Commit {
        files,
        left_behind: Vec::new(),
        ignored: Vec::new(),
    })
}
