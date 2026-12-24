//! Where a request made for an Assembly counts on its line, as the page server places it when it
//! counts the request (the Feature "Count what an Assembly cost"): in the current cycle, in the
//! task it was made for, and in the open round of the gate of the cycle's station. A gate's
//! round is open until the agent sends a version of its block, which closes it as that version's;
//! while the version waits on the person, and once the gate has passed, a request counts toward
//! no gate.

use crate::assembly::gates::{self, GateState};
use crate::log::YardLog;
use crate::record::line::{GateId, StationGate};
use crate::session::placed::{Placed, Round};
use crate::{Agent, query, stages};

/// Where a request `agent` made counts on the line of the Assembly `log` holds, `named` the task its
/// event names, by its id; none for a plain Yard Log, or where that task is not assigned to `agent`.
#[must_use]
pub fn place(log: &YardLog, agent: &Agent, named: Option<&str>) -> Option<Placed> {
    let assembly = log.assembly()?;
    let cycle = assembly.current()?;
    let gate = assembly
        .line
        .station(&cycle.station)
        .and_then(|(_, station)| station.gate.as_ref())
        .map(StationGate::id);
    let task = match named {
        Some(id) => Some(stages::named(log, agent, id)?.1.key.to_string()),
        None => active_task(log, agent),
    };
    Some(Placed {
        cycle: cycle.key.to_string(),
        task,
        round: gate.and_then(|gate| open_round(log, gate)),
    })
}

/// The key of the active task `agent` works.
fn active_task(log: &YardLog, agent: &Agent) -> Option<String> {
    let task = log.blocks().find(|block| {
        query::worker(block).is_some_and(|worker| log.lineage.same(&worker, agent))
    })?;
    Some(task.key.to_string())
}

/// The open round of `gate`: while it is not reached, the round its block's next version sent
/// closes, one more than the submissions that sent a block serving it.
fn open_round(log: &YardLog, gate: &GateId) -> Option<Round> {
    if gates::state(log, gate) != GateState::NotReached {
        return None;
    }
    let sent = log
        .root
        .submissions
        .iter()
        .filter(|submission| {
            submission.blocks.iter().any(|key| {
                log.block(*key)
                    .is_some_and(|(_, block)| gates::served(block) == Some(gate))
            })
        })
        .count();
    Some(Round {
        gate: gate.as_str().to_owned(),
        number: u32::try_from(sent).map_or(u32::MAX, |sent| sent.saturating_add(1)),
    })
}
