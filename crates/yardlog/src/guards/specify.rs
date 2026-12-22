//! The rule that keeps an Assembly's `spec/` to Specify (the Feature "Specify the intent"): an edit
//! or a commit that changes `spec/` at any other station is refused, naming the station, whatever
//! the repository's level. While a rebase or a merge is stopped in the tree (the Feature "Follow the
//! base"), it lets through an edit of files under `spec/` that git holds as unmerged; a commit then
//! continues the rebase or the merge, which no rule over a commit of `spec/` holds.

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
/// Assembly stands past Specify; none where a rebase or a merge is stopped and git holds each of
/// its files under `spec/` as unmerged.
pub(super) fn edit(mode: Mode, files: &[File], facts: Facts) -> Option<Breach> {
    let resolving = facts.stopped.is_some_and(|unmerged| {
        (files.iter().filter(|file| file.place() == Place::Spec))
            .all(|file| (file.path.as_ref()).is_some_and(|path| unmerged.contains(path)))
    });
    if resolving {
        return None;
    }
    outside_specify(mode, facts)
}

/// Whether a commit continues a rebase or a merge stopped in the tree of an Assembly that stands
/// past Specify, which no rule over a commit of `spec/` holds.
pub(super) fn continues(facts: Facts) -> bool {
    facts.stopped.is_some() && past_specify(facts.assembly).is_some()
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
