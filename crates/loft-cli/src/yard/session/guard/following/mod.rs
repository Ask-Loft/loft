//! What a guard reads of a rebase, a merge or a pull of an Assembly's base (the Feature "Follow
//! the base"). A shell call's command brings the base into the Assembly's branch where a revision
//! it names, or the branch's upstream where it names none, is the local base branch or the
//! remote-tracking branch that branch tracks, by its short or its full name, with any suffix that
//! names an ancestor, or the upstream of either; and where the branch does not hold that revision
//! yet. Under any other name, a revision brings the base where git resolves it to a commit the
//! base as last fetched holds and the branch does not, such as a commit's id, a tag, `FETCH_HEAD`
//! or the branch checked out before, `-` or `@{-1}`, or, named by `FETCH_HEAD` or a commit's id, to
//! a later commit of the base, one that holds the base as last fetched; and one the guard cannot
//! read, a word the shell expands or `@{-1}` once a checkout of the same call moved it, counts as
//! the base. A pull fetches first, so one that names the base brings it whatever the branch holds,
//! and so does a rebase or a merge after a fetch of the same call, which also counts `FETCH_HEAD`
//! as the base where that fetch may bring it ([`names`]). At Build with no task active, the move
//! the branch lacks, as git last fetched the base, is measured as a read measures it
//! ([`against`]), and only one measured as changing nothing agreed goes through: one that changes
//! what was agreed is held, and so is one that cannot be measured, as a pull's, one after a fetch
//! of the same call, one the guard cannot read, one that brings a commit the base as last fetched
//! lacks, from the local base branch ahead of it or a later commit of the base, and one git cannot
//! measure. An answer of the person to a base-move question
//! chose it where they chose a rebase for a commit that holds the revision, which only a revision
//! read before the call runs can show. Only git's configuration and its commits are read: nothing
//! is fetched. Where an Assembly's approved spec diff is held is read here too ([`pinned`]).

mod against;
mod names;
pub mod pinned;

use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use yardlog::YardLog;
use yardlog::assembly::base_move::rebase_chosen;
use yardlog::guards::{self, Action, Follow, Integration, Rule, Unseen};
use yardlog::log::Root;

use super::{Judged, Subject, judge, opened, root_at};
use crate::yard::branch::Branch;
use crate::yard::session::consult::Brings;
pub use against::{Against, FoundMain};
use names::Names;

/// The breach of the first of `brought` that brings an Assembly's base into its branch and breaks
/// a rule, started by `subject`'s agent; and each worktree located on the way, for the call's next
/// judge.
pub(super) fn judged(subject: Subject, brought: &[Brings]) -> (Option<Judged>, Vec<Seen>) {
    let mut seen = Vec::new();
    for brings in brought {
        let at = Seen::take(&mut seen, Path::new(&brings.dir));
        let judged = at
            .follows(brings)
            .and_then(|action| at.judged(subject, action));
        seen.push(at);
        if judged.is_some() {
            return (judged, seen);
        }
    }
    (None, seen)
}

/// A worktree a guard located for a shell call from the directory `dir`: its branch with its Yard
/// Log's root, none where it holds no Yard Log, and its open Yard Log once read. A later judge of
/// the same call that reads that worktree asks git nothing again.
pub(super) struct Seen {
    dir: PathBuf,
    found: Option<(Branch, Root)>,
    log: OnceCell<Option<YardLog>>,
}

impl Seen {
    /// The worktree at `dir`, as [`root_at`] locates it.
    fn at(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
            found: root_at(dir),
            log: OnceCell::new(),
        }
    }

    /// The worktree of `seen` at `dir`, taken out of it, where it holds one: one located from
    /// `dir`, or whose top `dir` is.
    pub(super) fn find(seen: &mut Vec<Self>, dir: &Path) -> Option<Self> {
        let at = seen.iter().position(|each| {
            each.dir == dir || (each.found.as_ref()).is_some_and(|(branch, _)| branch.tree() == dir)
        })?;
        Some(seen.swap_remove(at))
    }

    /// The worktree of `seen` at `dir`, taken out of it, or else located.
    pub(super) fn take(seen: &mut Vec<Self>, dir: &Path) -> Self {
        Self::find(seen, dir).unwrap_or_else(|| Self::at(dir))
    }

    /// Whether the root of its Yard Log holds an Assembly the person paused.
    pub(super) fn paused(&self) -> bool {
        (self.found.as_ref())
            .and_then(|(_, root)| root.assembly.as_ref()?.open_pause())
            .is_some()
    }

    /// The branch's Yard Log, where it is open, read once.
    fn open(&self) -> Option<&YardLog> {
        let (branch, _) = self.found.as_ref()?;
        self.log.get_or_init(|| opened(branch)).as_ref()
    }

    /// The branch's open Yard Log and the top of its worktree.
    pub(super) fn into_open(self) -> Option<(YardLog, PathBuf)> {
        let Self { found, log, .. } = self;
        let (branch, _) = found?;
        let log = log.into_inner().flatten().or_else(|| opened(&branch))?;
        Some((log, branch.tree().to_owned()))
    }

    /// The breach of `action`, started by `subject`'s agent, judged against its open Yard Log.
    fn judged(&self, subject: Subject, action: Action) -> Option<Judged> {
        let (branch, _) = self.found.as_ref()?;
        judge(subject, (self.open()?, branch.tree()), &[action], false).pop()
    }

    /// The action of the Assembly whose branch `brings` brings its base into; none where Yard Log
    /// is plain or closed, the command brings no base, or the Assembly's root shows that no rule
    /// can hold it: not paused, and at a station where it follows its base freely. At Build with
    /// no task active, a move measured as changing nothing agreed goes through, one git cannot
    /// measure carries git's reason as [`Unseen::Unmeasured`], and the move is measured there
    /// alone, only where it is read before the call runs and the base as last fetched holds what
    /// it brings ([`Names::unfetched`]). Where git cannot tell the base's names, or whether the
    /// branch holds the revision, the move cannot be measured either, whatever it names. Whether
    /// the person chose a rebase for it is asked of git only where a rule reads it.
    fn follows(&self, brings: &Brings) -> Option<Action> {
        let (branch, root) = self.found.as_ref()?;
        let assembly = root.assembly.as_deref()?;
        let paused = assembly.open_pause().is_some();
        let rule = guards::follow_rule(Some(assembly));
        if root.closed.is_some() || !(paused || rule.is_some()) {
            return None;
        }
        let log = self.open()?;
        let active = guards::active_tasks(log);
        let tree = branch.tree();
        let names = match Names::read(&branch.git, tree, (&root.base, branch.store.branch())) {
            Ok(names) => names,
            // Where git cannot tell the base's names, any revision may be the base.
            Err(why) => {
                let (by, base, unseen) =
                    (brings.by, root.base.clone(), Some(Unseen::Unmeasured(why)));
                let (chosen, changes) = (false, Vec::new());
                let follow = Follow {
                    by,
                    base,
                    chosen,
                    active,
                    unseen,
                    changes,
                };
                return Some(Action::FollowBase(follow));
            }
        };
        let (revision, base, mut unseen) = names.found((&branch.git, tree), brings)?;
        let holds = |of: &str| branch.git.holds_commit(tree, &revision, of);
        // What a pull's own fetch or an earlier one moves, or what the guard cannot read, the
        // branch's commits say nothing of.
        if unseen.is_none() && brings.by != Integration::Pull {
            unseen = match holds("HEAD") {
                Ok(true) => return None,
                Ok(false) => names.unfetched(&revision, holds),
                Err(error) => Some(Unseen::Unmeasured(error.to_string())),
            };
        }
        let seen = unseen.is_none() && brings.by != Integration::Pull;
        let between = !paused && rule == Some(Rule::FollowBaseMidTask) && active.is_empty();
        let mut changes = Vec::new();
        if between && seen {
            match against::agreed_moved(branch, log) {
                Ok(agreed) if agreed.is_empty() => return None,
                Ok(agreed) => changes = agreed,
                Err(why) => unseen = Some(Unseen::Unmeasured(why)),
            }
        }
        let asks = rule == Some(Rule::FollowBaseUnasked) || !changes.is_empty();
        let chosen = !paused
            && seen
            && asks
            && rebase_chosen(log).any(|commit| holds(commit).unwrap_or(false));
        let follow = Follow {
            by: brings.by,
            base,
            chosen,
            active,
            unseen,
            changes,
        };
        Some(Action::FollowBase(follow))
    }
}
