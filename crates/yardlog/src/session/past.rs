//! Yard Log as it stood at an earlier moment, by the time each of its records was made: where an agent stood when
//! an event was made is told by it, however late that event is told of.

use crate::log::Block;
use crate::{Act, Time, YardLog};

/// When the last change of `log` by the second `at` was made, where it changed again since: `log` tells of any
/// moment between the two alike. None where it is still as it stood then.
#[must_use]
pub fn last_change(log: &YardLog, at: Time) -> Option<Time> {
    let (before, since): (Vec<&Act>, Vec<&Act>) =
        log.root.acts.iter().partition(|act| act.at <= at);
    let last = before.iter().map(|act| act.at).max();
    (!since.is_empty()).then(|| last.unwrap_or(at))
}

/// `log` as it stood at the end of the second `at`, for what places an agent's work alone: its stages and their
/// blocks, its submissions and an Assembly's cycles and returns; the rest is as it is now. Before `log` was
/// opened it held none of them. None where that cannot be told: a merge that was settled later, or is not yet,
/// brought records of an earlier time into it.
#[must_use]
pub fn as_of(log: &YardLog, at: Time) -> Option<YardLog> {
    let later = |act: &Act| act.at > at;
    let root = &log.root;
    if root.unsettled_since.is_some() || root.settlings.iter().any(|it| later(&it.act)) {
        return None;
    }
    let mut then = log.clone();
    then.root.submissions.retain_mut(|submission| {
        submission.changes.retain(|change| !later(&change.act));
        !submission.changes.is_empty()
    });
    if let Some(assembly) = &mut then.root.assembly {
        assembly.cycles.retain(|cycle| !later(&cycle.act));
        assembly.returns.retain(|back| !later(&back.deed.act));
    }
    let stood = |block: &mut Block| {
        block.versions.retain(|version| !later(&version.act));
        block.responses.retain(|response| !later(&response.act));
        !block.versions.is_empty()
    };
    then.stages.retain_mut(|file| {
        file.blocks.retain_mut(stood);
        stood(&mut file.stage)
    });
    Some(then)
}
