//! A call that acts only in the worktree of another Assembly's branch while the Assembly its agent
//! works in is paused (the Feature "Stop and resume an Assembly"): the pause where the agent works
//! does not hold it, and it is judged in that worktree, as a call made there. Where it acts is
//! read from its words: the files it edits, the directories its commands run in and the paths they
//! name; a call whose words show nowhere, or more than one worktree, is judged where the agent
//! works.

use std::path::{Path, PathBuf};

use yardlog::Agent;
use yardlog_store::home::Home;

use super::following::Seen;
use super::root_at;
use crate::yard::working_tree::{self, is_top, real};

/// The top of the worktree of another Assembly's branch that holds each of `places`, where a call
/// of `agent` made in `dir` acts, and where the Assembly of the agent's working tree is paused;
/// none otherwise. The agent's worktree, once located, is kept in `seen` for the call's judge.
pub(super) fn tree(
    home: Option<&Home>,
    agent: &Agent,
    dir: &Path,
    places: &[PathBuf],
    seen: &mut Vec<Seen>,
) -> Option<PathBuf> {
    let there = one_top(places)?;
    let own = working_tree::resolve(home, agent, dir).unwrap_or_else(|_| dir.to_owned());
    if yard_top(&own).as_ref() == Some(&there) {
        return None;
    }
    let at = Seen::take(seen, &own);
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
    let (first, rest) = places.split_first()?;
    let top = yard_top(first)?;
    rest.iter()
        .all(|place| yard_top(place).as_ref() == Some(&top))
        .then_some(top)
}

/// The top of the worktree that holds `place` and Yard Log, by its real path: the nearest
/// directory at or above it that holds `.yard/`, short of the top of a worktree that does not.
fn yard_top(place: &Path) -> Option<PathBuf> {
    let place = real(place);
    for each in place.ancestors() {
        if each.join(".yard").is_dir() {
            return Some(each.to_owned());
        }
        if is_top(each) {
            return None;
        }
    }
    None
}
