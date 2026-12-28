//! A call that acts only in the worktree of another Assembly's branch while the Assembly its agent
//! works in is paused (the Feature "Stop and resume an Assembly"): the pause where the agent works
//! does not hold it, and it is judged in that worktree, as a call made there. Where it acts is
//! read from its words: the files it edits, the directories its commands run in and the paths they
//! name; a call whose words show nowhere, or more than one worktree, is judged where the agent
//! works.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::following::Seen;
use super::{root_at, yard_dir};
use crate::yard::working_tree::real;

/// The top of the worktree of another Assembly's branch that holds each of `places`, where a call
/// of an agent whose working tree is `own` acts, and where the Assembly of `own` is paused; none
/// otherwise. The agent's worktree, once located, is kept in `seen` for the call's judge.
pub(super) fn tree(own: &Path, places: &[PathBuf], seen: &mut Vec<Seen>) -> Option<PathBuf> {
    let there = one_top(places)?;
    if yard_top(own).as_ref() == Some(&there) {
        return None;
    }
    let at = Seen::take(seen, own);
    let paused = at.paused();
    seen.push(at);
    if !paused {
        return None;
    }
    let (branch, root) = root_at(&there)?;
    (root.assembly.is_some() && real(branch.tree()) == there).then_some(there)
}

/// The one worktree top, by its real path, that holds Yard Log and each of `places`; none where
/// there are none, or one lies in no such worktree or in another.
fn one_top(places: &[PathBuf]) -> Option<PathBuf> {
    let mut tops =
        (places.iter().collect::<BTreeSet<_>>().into_iter()).map(|place| yard_top(place));
    let top = tops.next()??;
    tops.all(|each| each.as_ref() == Some(&top)).then_some(top)
}

/// The top of the worktree that holds `place` and Yard Log, by its real path: the nearest
/// directory at or above it that holds `.yard/`, short of the top of a worktree that does not.
fn yard_top(place: &Path) -> Option<PathBuf> {
    yard_dir(&real(place)).map(Path::to_owned)
}
