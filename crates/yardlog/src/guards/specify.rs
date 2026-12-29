//! The rule that keeps an Assembly's `spec/` to Specify (the Feature "Specify the intent"): an edit
//! or a commit that changes `spec/` at any other station is refused, naming the station, whatever
//! the repository's level, but for a commit whose `spec/` holds the state root the gate spec
//! approved pinned, the commit made once the person approved, which the caller lets through
//! before asking this rule. While a rebase or a merge that brings the Assembly's base is stopped in
//! the tree (the Feature "Follow the base"), at any station, it lets through an edit of files under
//! `spec/` that git holds as unmerged, and the rule of `spec` an edit of files elsewhere that git
//! holds as unmerged or that the stop changes, with new files beside those; and a commit that
//! holds under `spec/` only the paths the stop may bring
//! continues the rebase or the merge, which no rule over a commit of `spec/` holds. A stop that
//! brings no base lifts nothing.

use super::{Breach, Facts, File, Place, Rule};
use crate::modes::Mode;
use crate::record::assembly::Assembly;
use crate::record::line::{GateId, SPEC_APPROVED, StationId};

/// The station of `assembly` where it stands at one other than Specify, the station the gate
/// spec approved ends: `spec/` changes at Specify alone. None for a plain Yard Log, a shipped
/// Assembly and a line with no such gate.
#[must_use]
pub fn past_specify(assembly: Option<&Assembly>) -> Option<&StationId> {
    let assembly = assembly.filter(|assembly| !assembly.merge_recorded())?;
    let station = &assembly.current()?.station;
    let (_, specify) = assembly
        .line
        .station_of_gate(&GateId::parse(SPEC_APPROVED).ok()?)?;
    (&specify.id != station).then_some(station)
}

/// The breach of an edit of `files`, which change `spec/`, by an agent in `mode`, where the
/// Assembly stands past Specify; none where a rebase or a merge of its base is stopped and git
/// holds each of its files under `spec/` as unmerged.
pub(super) fn edit(mode: Mode, files: &[File], facts: Facts) -> Option<Breach> {
    let resolving = facts.stopped.is_some_and(|stop| {
        (files.iter().filter(|file| file.place() == Place::Spec))
            .all(|file| (file.path.as_ref()).is_some_and(|path| stop.unmerged.contains(path)))
    });
    if resolving {
        return None;
    }
    outside_specify(mode, facts)
}

/// Whether the rebase or the merge of the Assembly's base stopped in the tree carries each file of
/// `files` that lies elsewhere in it: git holds it as unmerged, or the stop changes it against the
/// commit checked out, or it is a new file beside one the stop changes. An agent in `spec`, at
/// Specify as at any station, resolves the stop in them and keeps it passing the checks, which the
/// rule of `spec` over such files does not hold.
pub(super) fn carried_elsewhere(files: &[File], facts: Facts) -> bool {
    facts.stopped.is_some_and(|stop| {
        let carried = |path: &String| stop.unmerged.contains(path) || stop.changed.contains(path);
        (files.iter().filter(|file| file.place() == Place::Elsewhere))
            .all(|file| (file.path.as_ref()).is_some_and(carried))
    })
}

/// Whether a commit whose paths under `spec/` are `spec` continues a rebase or a merge of the base
/// stopped in an Assembly's tree, at any station: each is a path the stop may bring. No rule over
/// a commit of `spec/` holds it.
pub(super) fn continues(spec: &[&str], facts: Facts) -> bool {
    facts.assembly.is_some()
        && facts.stopped.is_some_and(|stop| {
            (spec.iter()).all(|path| stop.continued.iter().any(|carried| carried == path))
        })
}

/// The breach of a change of `spec/` by an agent in `mode`, where the Assembly stands past
/// Specify; the rule holds whatever the repository's level.
pub(super) fn outside_specify(mode: Mode, facts: Facts) -> Option<Breach> {
    let station = past_specify(facts.assembly)?;
    Some(Breach {
        rule: Rule::SpecOutsideSpecify,
        mode,
        what: format!(
            "`spec/` is changed while the Assembly is at `{station}`, and `spec/` changes only \
             once the Assembly is sent back to Specify."
        )
        .into(),
        steps: vec![
            "Leave `spec/` as the person approved it, or ask the person to send the Assembly back to Specify."
                .to_owned(),
        ],
    })
}
