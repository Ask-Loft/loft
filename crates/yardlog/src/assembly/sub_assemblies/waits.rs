//! Where a sub-assembly of a main Assembly's split stands to start (the Feature "Start a
//! sub-assembly"), by the sub-assemblies before it that its `waitsOn` names: ready where each of
//! them has merged, as where it names none; waiting while one of them is neither shipped nor
//! dropped; and blocked where none of them is still at work and one was dropped, which leaves it
//! to the person to drop it or have it started. A sub-assembly has merged once the main's task for
//! it is done, as the record of its merge makes it, and is dropped once that task is dropped.

use crate::assembly::{answered, gates};
use crate::log::YardLog;
use crate::query::task_for;
use crate::record::body::TaskState;
use crate::record::intent::SubPlan;
use crate::record::line::{GateId, PLAN_APPROVED};

/// How a sub-assembly that has not started stands to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    /// It waits on none, or each sub-assembly it waits on has merged.
    Ready,
    /// The sub-assemblies it waits on that are neither shipped nor dropped, by their numbers.
    Waiting(Vec<u32>),
    /// The sub-assemblies it waits on that were dropped, by their numbers, where none it waits on
    /// is still at work: the person drops it or has it started.
    Blocked(Vec<u32>),
}

/// The sub-assemblies of the split of the main whose Yard Log is `main` that `planned` waits on
/// and that have not merged, each by its number: those neither shipped nor dropped, then those
/// dropped.
fn unmerged(main: &YardLog, planned: &SubPlan) -> (Vec<u32>, Vec<u32>) {
    let (mut at_work, mut dropped) = (Vec::new(), Vec::new());
    for &number in &planned.waits_on {
        match task_for(main, number).map(|task| task.state) {
            Some(TaskState::Done) => {}
            Some(TaskState::Dropped) => dropped.push(number),
            _ => at_work.push(number),
        }
    }
    (at_work, dropped)
}

/// How the sub-assembly `number` of the split of the main whose Yard Log is `main` stands to
/// start; none until the person approves the main's plan, and none for one that has started, or
/// whose task is done or dropped.
#[must_use]
pub fn readiness(main: &YardLog, number: u32) -> Option<Readiness> {
    let plan = GateId::parse(PLAN_APPROVED).expect("a gate's id");
    if !gates::passed(main, &plan) {
        return None;
    }
    let planned = answered::asked(main).and_then(|intent| answered::sub(intent, number))?;
    if let Some(task) = task_for(main, number) {
        let started = (task.sub_assembly.as_ref()).is_some_and(|sub| sub.started.is_some());
        if started || matches!(task.state, TaskState::Done | TaskState::Dropped) {
            return None;
        }
    }
    Some(match unmerged(main, planned) {
        (at_work, _) if !at_work.is_empty() => Readiness::Waiting(at_work),
        (_, dropped) if !dropped.is_empty() => Readiness::Blocked(dropped),
        _ => Readiness::Ready,
    })
}
