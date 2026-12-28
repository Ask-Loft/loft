//! The rules a batch is held to by the gaps it raises (the Feature "Raise a spec gap in the
//! main"): a gap is raised in a main Assembly whose intent holds a split, names a sub-assembly of
//! that split that stands at Build, and stands only on nodes of that sub-assembly's part. The
//! station of a started sub-assembly is its own Yard Log's, which the caller reads; one no worktree
//! holds is let through.

use crate::assembly::returns::gaps;
use crate::assembly::{Facts, answered, titles};
use crate::input::{Fault, Input, Request};
use crate::log::YardLog;
use crate::query::task_for;
use crate::record::body::TaskState;
use crate::record::line::BUILD;

/// The faults of the gap that `input` raises in `log`, each named.
pub(super) fn asked(log: &YardLog, input: &Input, facts: &Facts) -> Vec<Fault> {
    let Request::Question { gap: Some(gap), .. } = &input.request else {
        return Vec::new();
    };
    let split = answered::asked(log).map_or(0, |intent| intent.split.len());
    if log.assembly().is_none() || split == 0 {
        return vec![Fault::at(
            input,
            "gap",
            "a gap is raised in a main Assembly, whose intent holds a split, and this Yard Log's \
             holds no split: raise it in the main's Yard Log",
        )];
    }
    let number = gap.number;
    if usize::try_from(number).map_or(true, |number| number > split) {
        return vec![Fault::at(
            input,
            "gap",
            format!(
                "names sub-assembly {number}, which the split does not hold: it holds \
                 sub-assemblies 1 to {split}"
            ),
        )];
    }
    let mut faults: Vec<Fault> = unbuilt(log, number, facts)
        .map(|why| {
            Fault::at(
                input,
                "gap",
                format!("sub-assembly {number} {why}: a gap is raised from its Build"),
            )
        })
        .into_iter()
        .collect();
    faults.extend(gaps::outside(log, gap).into_iter().map(|key| {
        Fault::at(
            input,
            "gap",
            format!(
                "names `{key}`, which is not a node of sub-assembly {number}'s part: name only \
                 the nodes of its part the gap stands on, or none"
            ),
        )
    }));
    faults
}

/// Why the sub-assembly `number` of the main whose Yard Log is `log` is not at Build, where it is
/// not: it has not started, merged, was dropped, or stands at another station.
fn unbuilt(log: &YardLog, number: u32, facts: &Facts) -> Option<String> {
    let task = task_for(log, number);
    match task.map(|task| task.state) {
        Some(TaskState::Done) => return Some("has merged".to_owned()),
        Some(TaskState::Dropped) => return Some("was dropped".to_owned()),
        _ => {}
    }
    let started = task.and_then(|task| task.sub_assembly.as_ref()?.started.as_ref());
    if started.is_none() {
        return Some("has not started".to_owned());
    }
    let station = facts.subs_at.get(&number)?;
    if station.as_str() == BUILD {
        return None;
    }
    let assembly = log.assembly()?;
    let title =
        (assembly.line.station(station)).map_or(station.as_str(), |(_, at)| titles::of_station(at));
    Some(format!("is at {title}"))
}
