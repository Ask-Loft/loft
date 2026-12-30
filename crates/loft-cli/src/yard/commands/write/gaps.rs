//! What a write learns of the sub-assemblies its gaps name (the Feature "Raise a spec gap in the
//! main"): the station each started one stands at, as its own Yard Log, which a worktree on its
//! branch holds, gives it. One no worktree holds is left out.

use std::collections::BTreeMap;

use yardlog::input::{Input, Request};
use yardlog::query::task_for;
use yardlog::record::line::StationId;
use yardlog_store::Held;

use crate::yard::branch::{Branch, log_of};

/// The station of each started sub-assembly that a gap of `inputs` names, by its number, read from
/// the Yard Log beside the main's branch `branch`, Yard Log being as `held` holds it.
pub(super) fn stations(branch: &Branch, held: &Held, inputs: &[Input]) -> BTreeMap<u32, StationId> {
    let Some(main) = log_of(held) else {
        return BTreeMap::new();
    };
    let named = inputs.iter().filter_map(|input| match &input.request {
        Request::Question { gap: Some(gap), .. } => Some(gap.number),
        _ => None,
    });
    named
        .filter_map(|number| {
            let task = task_for(main, number)?;
            let started = task.sub_assembly.as_ref()?.started.as_ref()?;
            let (_, sub) = branch.sub_assembly(started, None).ok()?;
            let station = sub.assembly()?.current()?.station.clone();
            Some((number, station))
        })
        .collect()
}
