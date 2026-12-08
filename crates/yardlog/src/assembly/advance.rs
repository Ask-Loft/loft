//! How an Assembly moves along its line as its Yard Log changes, within the same change: the
//! person's approval of a block that serves the gate ending its station, or the agent making
//! active a stage of the next station where no gate ends the station, ends the current cycle and
//! starts the next. A gate that opens a station changes no cycle. The person sending it back, by
//! itself, with a rejection that names an earlier station or with the answers to issues, ends
//! the cycle as a return and starts one there. The caller says what only git knows: the branch's head, and the commits made
//! since the current cycle started.

use std::collections::BTreeSet;

use super::Facts;
use super::gates::served;
use crate::actor::act::Act;
use crate::input::{Input, Request};
use crate::log::{Block, Given, Response, StageFile, YardLog};
use crate::query::spec_view;
use crate::record::assembly::{Assembly, Cycle, CycleEnd, Deed, Ending, Pin, Return};
use crate::record::body::{Body, Status, Verdict};
use crate::record::keys::{BlockKey, CycleKey, ResponseKey, ReturnKey};
use crate::record::line::{Line, SPEC_APPROVED, StationId};

/// The place in the line of the current cycle's station.
fn at(assembly: &Assembly) -> Option<usize> {
    let current = assembly.current()?;
    assembly.line.station(&current.station).map(|(at, _)| at)
}

/// Ends the current cycle, where it has not ended, as `how` with `act`, keeping the branch's head
/// and the commits made in it.
pub(crate) fn end_current(assembly: &mut Assembly, how: Ending, act: &Act, facts: &Facts) {
    if let Some(current) = assembly.current_mut()
        && current.end.is_none()
    {
        current.end = Some(CycleEnd {
            act: act.clone(),
            how,
            head: facts.head.clone(),
            commits: facts.commits.clone(),
        });
    }
}

/// Ends the current cycle as `how` and starts one at `to`, both with `act`.
fn move_on(assembly: &mut Assembly, to: StationId, how: Ending, act: &Act, facts: &Facts) {
    end_current(assembly, how, act, facts);
    assembly.cycles.push(Cycle {
        key: CycleKey::mint(),
        station: to,
        act: act.clone(),
        head: facts.head.clone(),
        end: None,
    });
}

/// Sends the Assembly back as `back` records: ends the current cycle as sent back and starts
/// one at the station it names, both with `act`. Every gate that ends or opens that station or a
/// station after it reads as unpassed from then on (`gates::passing`).
pub(crate) fn send_back(assembly: &mut Assembly, back: Return, act: &Act, facts: &Facts) {
    let to = back.to.clone();
    let how = Ending::Returned(back.key);
    assembly.returns.push(back);
    move_on(assembly, to, how, act, facts);
}

/// The return a rejection recorded with `act` makes, where the person rejected the block `key`
/// naming a station before the Assembly's: with the rejection's reason.
fn rejected(log: &YardLog, key: BlockKey, act: &Act) -> Option<Return> {
    let (_, block) = log.block(key)?;
    let assembly = log.assembly()?;
    let (response, station, reason) =
        block
            .responses
            .iter()
            .find_map(|response| match &response.given {
                Given::Outcome {
                    verdict: Verdict::Rejected,
                    reason,
                    station: Some(station),
                } if response.act.revision == act.revision => Some((response, station, reason)),
                _ => None,
            })?;
    back_to(assembly, response, station, act).map(|back| Return {
        reason: reason.clone().unwrap_or_default(),
        rejection: Some(response.key),
        ..back
    })
}

/// An issue the person answered, with the station their answer picked.
struct Pick<'a> {
    issue: BlockKey,
    response: &'a Response,
    station: &'a StationId,
    /// The place of `station` in the line.
    at: usize,
    /// The issue's prompt, followed by the person's own words where they gave any.
    text: String,
}

/// The issue `block` as the person answered it with `act`, with the station their answer picked
/// on `line`.
fn pick<'a>(block: &'a Block, line: &'a Line, act: &Act) -> Option<Pick<'a>> {
    let Body::Question(question) = &block.current().body else {
        return None;
    };
    question.issue.as_ref()?;
    let (response, chosen, words) =
        (block.responses.iter()).find_map(|response| match &response.given {
            Given::Answer { chosen, words, .. } if response.act.revision == act.revision => {
                Some((response, chosen.first()?, words))
            }
            _ => None,
        })?;
    let station = super::qa::picked(line, chosen)?;
    let (at, _) = line.station(station)?;
    let text = match words.as_deref().map(str::trim) {
        Some(words) if !words.is_empty() => format!("{}\n\n{words}", question.prompt),
        _ => question.prompt.clone(),
    };
    Some(Pick {
        issue: block.key,
        response,
        station,
        at,
        text,
    })
}

/// The return the answers recorded with `act` make, where the person answered issues among the
/// blocks `recorded` with stations before the Assembly's: one return, to the earliest of those
/// stations, naming each of those issues, with their prompts and the person's words as its reason.
fn picked(log: &YardLog, recorded: &[BlockKey], act: &Act) -> Option<Return> {
    let assembly = log.assembly()?;
    let (current, _) = assembly.line.station(&assembly.current()?.station)?;
    let picks: Vec<Pick> = (recorded.iter())
        .filter_map(|key| pick(log.block(*key)?.1, &assembly.line, act))
        .filter(|pick| pick.at < current)
        .collect();
    let earliest = picks.iter().min_by_key(|pick| pick.at)?;
    back_to(assembly, earliest.response, earliest.station, act).map(|back| Return {
        reason: (picks.iter().map(|pick| pick.text.as_str()))
            .collect::<Vec<_>>()
            .join("\n\n"),
        issues: picks.iter().map(|pick| pick.issue).collect(),
        ..back
    })
}

/// Names in each return of issues of `assembly`, in turn, every issue among the blocks of
/// `stages` that the person answered with it with a station before the one it left, but those
/// another return names. A `loft` that sent the Assembly back for the first of the issues answered
/// together named that one alone, and sent it back for no other whose station no longer lay
/// before the Assembly's.
pub(crate) fn name_every_issue(assembly: &mut Assembly, stages: &[StageFile]) {
    let mut named: BTreeSet<BlockKey> = (assembly.returns.iter())
        .flat_map(|back| back.issues.iter().copied())
        .collect();
    let mut missed = Vec::new();
    for (at, back) in assembly.returns.iter().enumerate() {
        let Some((from, _)) = assembly.line.station(&back.from) else {
            continue;
        };
        if back.issues.is_empty() {
            continue;
        }
        let more: Vec<BlockKey> = (stages.iter().flat_map(|file| &file.blocks))
            .filter(|block| !named.contains(&block.key))
            .filter_map(|block| pick(block, &assembly.line, &back.deed.act))
            .filter(|pick| pick.at < from)
            .map(|pick| pick.issue)
            .collect();
        named.extend(&more);
        missed.push((at, more));
    }
    for (at, more) in missed {
        assembly.returns[at].issues.extend(more);
    }
}

/// The return the person's `response`, recorded with `act`, makes to the station `to`, where it
/// lies before the Assembly's: with no reason and nothing that caused it, which the caller adds.
fn back_to(assembly: &Assembly, response: &Response, to: &StationId, act: &Act) -> Option<Return> {
    let current = assembly.current()?;
    let (at, _) = assembly.line.station(&current.station)?;
    let (before, _) = assembly.line.station(to)?;
    (before < at).then(|| Return {
        key: ReturnKey::mint(),
        deed: Deed {
            act: act.clone(),
            channel: Some(response.channel),
            recorder: None,
        },
        from: current.station.clone(),
        to: to.clone(),
        reason: String::new(),
        rejection: None,
        issues: Vec::new(),
    })
}

/// After a batch: a stage of the next station made active, where no gate ends the current
/// station, moves the Assembly there.
pub(crate) fn after_write(log: &mut YardLog, inputs: &[Input], act: &Act, facts: &Facts) {
    for input in inputs {
        let Request::Stage(stage) = &input.request else {
            continue;
        };
        if stage.status != Status::Active {
            continue;
        }
        let Some(block) = log.find(&input.id) else {
            continue;
        };
        let key = block.key;
        // A rewrite that names no station keeps the one Yard Log holds.
        let Some(station) = log.station_of(key).cloned() else {
            continue;
        };
        let Some(assembly) = log.root.assembly.as_deref_mut() else {
            return;
        };
        let (Some(current), Some((next, _))) = (at(assembly), assembly.line.station(&station))
        else {
            continue;
        };
        if next == current + 1 && assembly.line.ending_gate(current).is_none() {
            move_on(assembly, station, Ending::Stage(key.stage()), act, facts);
        }
    }
}

/// After the person's answers: the issues they answered with stations before the Assembly's send
/// it back once, to the earliest of them; a rejection that names a station before the Assembly's
/// sends it back there; an approval of the block serving the gate that ends the current station
/// moves the Assembly to the next station; and an approval passing spec approved pins the
/// `spec-change` view the approval followed.
pub(crate) fn after_answer(log: &mut YardLog, recorded: &[BlockKey], act: &Act, facts: &Facts) {
    if let Some(back) = picked(log, recorded, act)
        && let Some(assembly) = log.root.assembly.as_deref_mut()
    {
        send_back(assembly, back, act, facts);
    }
    for key in recorded {
        if let Some(back) = rejected(log, *key, act) {
            let Some(assembly) = log.root.assembly.as_deref_mut() else {
                return;
            };
            send_back(assembly, back, act, facts);
            continue;
        }
        let Some((gate, response)) = approved(log, *key, act) else {
            continue;
        };
        let pin = (gate.as_str() == SPEC_APPROVED)
            .then(|| spec_view(log, *key))
            .flatten()
            .and_then(|(view, recorded)| {
                Some(Pin {
                    act: act.clone(),
                    view: view.key,
                    state_root: recorded.state_root.clone()?,
                    commit: recorded.commit.clone(),
                })
            });
        let Some(assembly) = log.root.assembly.as_deref_mut() else {
            return;
        };
        assembly.pins.extend(pin);
        let Some(current) = at(assembly) else {
            continue;
        };
        let ends = assembly.line.ending_gate(current) == Some(&gate);
        let Some(next) = assembly
            .line
            .stations
            .get(current + 1)
            .map(|s| s.id.clone())
        else {
            continue;
        };
        if ends {
            let how = Ending::Gate {
                gate,
                approval: response,
            };
            move_on(assembly, next, how, act, facts);
        }
    }
}

/// The gate served by the block `key` and the approval of it recorded with `act`, where the
/// person approved it.
fn approved(
    log: &YardLog,
    key: BlockKey,
    act: &Act,
) -> Option<(crate::record::line::GateId, ResponseKey)> {
    let (_, block) = log.block(key)?;
    let gate = served(block)?.clone();
    let response = block.responses.iter().find(|response| {
        response.act.revision == act.revision
            && matches!(
                response.given,
                Given::Outcome {
                    verdict: Verdict::Approved,
                    ..
                }
            )
    })?;
    Some((gate, response.key))
}
