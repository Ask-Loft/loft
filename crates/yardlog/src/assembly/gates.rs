//! An Assembly's gates, as a read derives them from its blocks: a gate passes when the person
//! approves the block that serves it, waits on the person while that block is sent and not yet
//! decided, and is not reached otherwise. A return to the station a gate ends or opens, or to a
//! station before it, leaves the gate unpassed until it is approved again. A sub-assembly's gates
//! intent agreed and spec approved pass by the person's approval of its main's intent and spec
//! diff, as its cycles at Order and Specify record it.

use crate::actor::act::Time;
use crate::log::{Block, Given, Response, Version, YardLog, order};
use crate::query;
use crate::record::assembly::{Accepted, Cycle, Ending, Pin};
use crate::record::body::{Body, Verdict};
use crate::record::intent::Intent;
use crate::record::keys::Key;
use crate::record::line::{GateId, INTENT_AGREED, Line, SPEC_APPROVED, StationGate, StationId};

/// Where a gate stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    NotReached,
    Waiting,
    Passed,
}

impl GateState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotReached => "not reached",
            Self::Waiting => "waits on you",
            Self::Passed => "passed",
        }
    }
}

/// The gate a block serves, where it serves one.
#[must_use]
pub fn served(block: &Block) -> Option<&GateId> {
    match &block.current().body {
        Body::Approval(approval) => approval.gate.as_ref(),
        Body::Plan(plan) => plan.gate.as_ref(),
        _ => None,
    }
}

/// Whether a return to `to` unpasses `gate`: the gate ends or opens that station or a station
/// after it.
pub(crate) fn unpasses(line: &Line, to: &StationId, gate: &GateId) -> bool {
    (line.station_of_gate(gate).zip(line.station(to)))
        .is_some_and(|((holder, _), (sent_to, _))| sent_to <= holder)
}

/// When the latest return that unpasses `gate` was made.
fn unpassed_since(log: &YardLog, gate: &GateId) -> Option<(Time, Key)> {
    let assembly = log.assembly()?;
    (assembly.returns.iter())
        .filter(|back| unpasses(&assembly.line, &back.to, gate))
        .map(|back| order(&back.deed.act, back.key.key()))
        .max()
}

/// Whether a return made after the person's answer `response` to `block` unpassed the gate the
/// block serves: an approval reads as a rejection from then on, which the agent goes on from with
/// the return's reason.
#[must_use]
pub fn returned_since(log: &YardLog, block: &Block, response: &Response) -> bool {
    (served(block).and_then(|gate| unpassed_since(log, gate)))
        .is_some_and(|since| order(&response.act, response.key.key()) < since)
}

/// The approval that passed `gate`, with the block it decided: the latest approval that counts
/// for a block serving the gate, given after the last return that unpassed it.
#[must_use]
pub fn passing<'a>(log: &'a YardLog, gate: &GateId) -> Option<(&'a Block, &'a Response)> {
    let since = unpassed_since(log, gate);
    log.blocks()
        .filter(|block| served(block) == Some(gate))
        .filter_map(|block| query::counted(log, block).map(|response| (block, response)))
        .filter(|(_, response)| approves(response))
        .filter(|(_, response)| {
            since.is_none_or(|at| order(&response.act, response.key.key()) > at)
        })
        .max_by_key(|(_, response)| order(&response.act, response.key.key()))
}

/// The latest approval the person ever gave a block serving `gate`, with that block, in whichever
/// cycle they gave it: a return that unpassed the gate since, or the block sent again, keeps it.
#[must_use]
pub fn ever_approved<'a>(log: &'a YardLog, gate: &GateId) -> Option<(&'a Block, &'a Response)> {
    log.blocks()
        .filter(|block| served(block) == Some(gate))
        .flat_map(|block| {
            (block.responses.iter())
                .filter(|response| approves(response))
                .map(move |response| (block, response))
        })
        .max_by_key(|(_, response)| order(&response.act, response.key.key()))
}

/// The person's approval of the main Assembly's intent or spec diff by which a sub-assembly's
/// `gate` passed (the Features "Start a sub-assembly" and "Accept a sub-assembly's part in its
/// main"): the ending of the sub-assembly's cycle at the station `gate` ends, accepted in the
/// main, where no return has unpassed the gate since.
#[must_use]
pub fn accepted<'a>(log: &'a YardLog, gate: &GateId) -> Option<&'a Accepted> {
    let assembly = log.assembly()?;
    let since = unpassed_since(log, gate);
    let ends = |cycle: &Cycle| {
        let (at, _) = assembly.line.station(&cycle.station)?;
        Some(assembly.line.ending_gate(at)? == gate)
    };
    (assembly.cycles.iter())
        .filter(|cycle| ends(cycle) == Some(true))
        .filter_map(|cycle| Some((cycle, cycle.end.as_ref()?)))
        .filter(|(cycle, end)| since.is_none_or(|at| order(&end.act, cycle.key.key()) > at))
        .find_map(|(_, end)| match &end.how {
            Ending::Accepted(accepted) => Some(&**accepted),
            _ => None,
        })
}

/// The person's approval `response` of the block `block` of the main Assembly whose Yard Log is
/// `main`, as a sub-assembly's gate passes by it.
pub(crate) fn accepted_by(main: &YardLog, block: &Block, response: &Response) -> Accepted {
    Accepted {
        main: main.root.key,
        block: block.key,
        approval: response.key,
        act: response.act.clone(),
        channel: response.channel,
    }
}

/// Whether `gate` has passed: by the person's approval of the block that serves it, or, for a
/// sub-assembly's gate intent agreed or spec approved, by their approval of its main's intent or
/// spec diff.
#[must_use]
pub fn passed(log: &YardLog, gate: &GateId) -> bool {
    passing(log, gate).is_some() || accepted(log, gate).is_some()
}

/// The block of a sub-assembly that serves `gate`, which its main's approval passed, as its start
/// wrote it.
fn accepted_block<'a>(log: &'a YardLog, gate: &GateId) -> Option<(&'a Block, &'a Version)> {
    accepted(log, gate)?;
    let block = log.blocks().find(|block| served(block) == Some(gate))?;
    block.ordered().first().map(|version| (block, *version))
}

/// Where `gate` stands: passed, waiting on the person while a block serving it is held by an
/// open submission and not decided, and not reached otherwise.
#[must_use]
pub fn state(log: &YardLog, gate: &GateId) -> GateState {
    if passed(log, gate) {
        return GateState::Passed;
    }
    let waiting =
        (log.blocks()).any(|block| served(block) == Some(gate) && query::waits(log, block));
    if waiting {
        GateState::Waiting
    } else {
        GateState::NotReached
    }
}

/// The block that passed `gate` and the version of it the person approved, where the gate has
/// passed; for a sub-assembly's gate its main's approval passed, its own block serving the gate.
#[must_use]
pub fn approved<'a>(log: &'a YardLog, gate: &GateId) -> Option<(&'a Block, &'a Version)> {
    let Some((block, response)) = passing(log, gate) else {
        return accepted_block(log, gate);
    };
    version_decided(block, response).map(|version| (block, version))
}

/// The person's latest approval of `block` given by `by`, the time and the revision of an Act,
/// with the version of it that approval decided, though a return has unpassed the gate the block
/// serves since.
pub(crate) fn approval_by(block: &Block, by: (Time, u64)) -> Option<(&Response, &Version)> {
    let response = (block.responses.iter())
        .filter(|response| approves(response))
        .filter(|response| (response.act.at, response.act.revision) <= by)
        .max_by_key(|response| order(&response.act, response.key.key()))?;
    version_decided(block, response).map(|version| (response, version))
}

/// Whether `response` is the person's approval.
const fn approves(response: &Response) -> bool {
    matches!(
        response.given,
        Given::Outcome {
            verdict: Verdict::Approved,
            ..
        }
    )
}

/// The version of `block` that `response` decided: the one written last before it.
fn version_decided<'a>(block: &'a Block, response: &Response) -> Option<&'a Version> {
    let decided = order(&response.act, response.key.key());
    (block.ordered().into_iter().rev())
        .find(|version| order(&version.act, version.key.key()) < decided)
}

/// The Assembly's intent: the block serving the gate intent agreed, which ends the line's first
/// station, and the version of it the person approved, where the gate has passed.
#[must_use]
pub fn intent(log: &YardLog) -> Option<(&Block, &Version)> {
    let line = &log.assembly()?.line;
    let gate = line
        .ending_gate(0)
        .filter(|gate| gate.as_str() == INTENT_AGREED)?;
    approved(log, gate)
}

/// The Assembly's agreed intent: what the version of its intent the person approved holds, where
/// the gate intent agreed has passed.
#[must_use]
pub fn agreed(log: &YardLog) -> Option<&Intent> {
    match &intent(log)?.1.body {
        Body::Approval(approval) => Some(&approval.intent),
        _ => None,
    }
}

/// The intent the spec diff's approval written as `version` answers: the block serving the gate
/// intent agreed and the version of it the person had approved last by then, though a return has
/// unpassed the gate since; for a sub-assembly, the intent its start took from its main.
#[must_use]
pub fn intent_at<'a>(log: &'a YardLog, version: &Version) -> Option<(&'a Block, &'a Version)> {
    approved_intent(log, Some(order(&version.act, version.key.key())))
}

/// The intent the person agreed last: the block serving the gate intent agreed and the version of
/// it they approved last, though a return has unpassed the gate since; for a sub-assembly, the
/// intent its start took from its main. None where no intent was ever agreed.
#[must_use]
pub fn last_agreed(log: &YardLog) -> Option<(&Block, &Version)> {
    approved_intent(log, None)
}

/// The block serving the gate intent agreed and the version of it the person had approved last
/// before `by`, where it is given, else at all; for a sub-assembly, the intent its start took from
/// its main.
fn approved_intent(log: &YardLog, by: Option<(Time, Key)>) -> Option<(&Block, &Version)> {
    let approvals = (log.blocks())
        .filter(|block| served(block).is_some_and(|gate| gate.as_str() == INTENT_AGREED))
        .flat_map(|block| {
            block
                .responses
                .iter()
                .map(move |response| (block, response))
        });
    let found = approvals
        .filter(|(_, response)| approves(response))
        .filter(|(_, response)| by.is_none_or(|by| order(&response.act, response.key.key()) < by))
        .max_by_key(|(_, response)| order(&response.act, response.key.key()));
    let Some((block, response)) = found else {
        return intent(log).filter(|_| log.is_sub_assembly());
    };
    version_decided(block, response).map(|version| (block, version))
}

/// The spec diff's approval: the block serving the gate spec approved and the version of it the
/// person approved, where the gate has passed.
#[must_use]
pub fn spec_approval(log: &YardLog) -> Option<(&Block, &Version)> {
    let line = &log.assembly()?.line;
    let gate = (line.stations.iter())
        .filter_map(|station| station.gate.as_ref().map(StationGate::id))
        .find(|gate| gate.as_str() == SPEC_APPROVED)?;
    approved(log, gate)
}

/// The pins of the Assembly whose Yard Log is `log`, each spec diff the person approved, in the
/// order they were made.
#[must_use]
pub fn pins(log: &YardLog) -> Vec<&Pin> {
    let mut pins: Vec<&Pin> = log
        .assembly()
        .map_or_else(Vec::new, |assembly| assembly.pins.iter().collect());
    pins.sort_by_key(|pin| (pin.act.at, pin.act.revision));
    pins
}

/// The pin of the spec diff the person approved last, where they approved one.
#[must_use]
pub fn latest_pin(log: &YardLog) -> Option<&Pin> {
    pins(log).pop()
}

/// The pin of the spec diff the person approved last, while the gate spec approved stands passed,
/// by their approval or, for a sub-assembly, by their approval of its main's spec diff; none
/// before it passes, and none while a return leaves it to pass again.
#[must_use]
pub fn standing_pin(log: &YardLog) -> Option<&Pin> {
    let gate = GateId::parse(SPEC_APPROVED).ok()?;
    passed(log, &gate).then(|| latest_pin(log)).flatten()
}

/// The `spec-change` view `pin` pinned and the version of it the person approved: the latest
/// version that recorded the state root the pin names, else the latest written by the pin's Act.
#[must_use]
pub fn pinned_view<'a>(log: &'a YardLog, pin: &Pin) -> Option<(&'a Block, &'a Version)> {
    let (_, block) = log.block(pin.view)?;
    let versions = block.ordered();
    let at_root = |version: &&&Version| match &version.body {
        Body::Loft(loft) => loft.recorded.state_root.as_deref() == Some(pin.state_root.as_str()),
        _ => false,
    };
    let by = (pin.act.at, pin.act.revision);
    let version = (versions.iter().rev().find(at_root)).or_else(|| {
        (versions.iter().rev()).find(|version| (version.act.at, version.act.revision) <= by)
    })?;
    Some((block, *version))
}
