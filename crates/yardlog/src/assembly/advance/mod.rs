//! How an Assembly moves along its line as its Yard Log changes, within the same change: the
//! person's approval of a block that serves the gate ending its station, or the agent making
//! active a stage of the next station where no gate ends the station, ends the current cycle and
//! starts the next. A gate that opens a station changes no cycle. The person sending it back, by
//! itself, or with the answers to issues, gaps and base-move questions and the rejections that name
//! an earlier station, all given while blocks waited on them making one return, ends the cycle as a
//! return and starts one there; the rejections that name the station it leaves go with that return
//! too. The person's answers move the Assembly only once no block waits on them. A sub-assembly's
//! batch that records a `spec-change` view holding its part of its main's approved spec diff moves
//! it on from Specify by the person's approval of the main's spec diff. While a move of the base
//! waits on the person, no gate passes. Either of those two moves marks the active stages of the
//! station it leaves done and the last stage of the next station active (`stages`). The caller
//! says what only git and the trees know: the branch's head, the commits made since the current
//! cycle started, whether such a view holds the part, and where the branch stands against its
//! base.

mod stages;

use std::borrow::Cow;
use std::collections::BTreeSet;

use super::Facts;
use super::base_move;
use super::gates::passing;
use super::returns::gaps;
use super::standing::place as at;
use crate::actor::act::{Act, Actor};
use crate::input::{Input, Request};
use crate::log::{Block, Given, Response, StageFile, Version, YardLog, order};
use crate::query::{self, spec_view};
use crate::record::assembly::{Assembly, Cycle, CycleEnd, Deed, Ending, Pin, Return};
use crate::record::body::{Body, Status, Verdict, View};
use crate::record::keys::{BlockKey, CycleKey, ReturnKey, VersionKey};
use crate::record::line::{BUILD, Line, SPEC_APPROVED, StationId};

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

/// Writes again, as it stands, each task of Build's stages that is neither done nor dropped,
/// where the cycle under way has just started at Build: its new version records that cycle and the
/// Act that started it, so that an active task goes on with the execution it had. It names the
/// version it repeats and stands next after it, so that it is the task's latest though that version
/// carries a later time, and gives way to a change another copy made to that version.
pub(crate) fn write_again_into_build(log: &mut YardLog) {
    if let Some((key, act)) = building(log).map(|cycle| (cycle.key, cycle.act.clone())) {
        write_again(log, key, &act, |_| true);
    }
}

/// Once a merge is settled with `act`: writes again, as [`write_again_into_build`] does but with
/// that Act, each such task whose latest version records a cycle other than the one under way at
/// Build. The other copy can bring one in, written after this copy's cycle started or in an
/// Assembly the merge left out.
pub(crate) fn write_merged_into_build(log: &mut YardLog, act: &Act) {
    if let Some(key) = building(log).map(|cycle| cycle.key) {
        let elsewhere = |version: &Version| version.cycle.is_some_and(|cycle| cycle != key);
        write_again(log, key, act, elsewhere);
    }
}

/// The cycle under way, where it is at Build.
fn building(log: &YardLog) -> Option<&Cycle> {
    let current = log.assembly()?.current()?;
    (current.station.as_str() == BUILD && current.end.is_none()).then_some(current)
}

/// Writes again with `act`, recording the cycle `key`, each task of Build's stages left to do
/// whose latest version is one `of` holds for.
fn write_again(log: &mut YardLog, key: CycleKey, act: &Act, of: impl Fn(&Version) -> bool) {
    for file in log.stages.iter_mut().filter(|file| stages::of(file, BUILD)) {
        for block in &mut file.blocks {
            let current = block.current();
            let left = matches!(&current.body, Body::Task(task) if task.state.is_unfinished());
            if !left || !of(current) {
                continue;
            }
            let again = Version {
                key: VersionKey::mint(),
                act: act.clone(),
                arrived: None,
                body: current.body.clone(),
                cycle: Some(key),
                repeats: Some(current.key),
            };
            block.versions.push(again);
        }
    }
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

/// What an answer of the person that sends the Assembly back answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answering {
    /// An issue, by its question.
    Issue(BlockKey),
    /// A gap of a main's sub-assembly, by its question, sent back to Specify.
    Gap(BlockKey),
    /// A base-move question.
    BaseMove,
    /// A block the person rejected.
    Rejection,
}

/// An answer of the person that names a station to send the Assembly to: an issue or a base-move
/// question answered with one, or a rejection that names one.
struct Sending<'a> {
    answering: Answering,
    response: &'a Response,
    station: &'a StationId,
    /// The place of `station` in the line.
    at: usize,
    /// The issue's prompt, the base-move question's move, or the rejection's reason.
    prompt: Cow<'a, str>,
    /// The person's own words, where they gave any.
    words: Option<&'a str>,
}

impl Sending<'_> {
    /// The issue's prompt or the move, followed by the person's own words where they gave any, or
    /// the rejection's reason.
    fn text(&self) -> String {
        match self.words {
            Some(words) => format!("{}\n\n{words}", self.prompt),
            None => self.prompt.clone().into_owned(),
        }
    }

    /// The issue it answers, where it answers one.
    const fn issue(&self) -> Option<BlockKey> {
        match self.answering {
            Answering::Issue(key) => Some(key),
            Answering::Gap(_) | Answering::BaseMove | Answering::Rejection => None,
        }
    }

    /// The gap it sends back, where it answers one.
    const fn gap(&self) -> Option<BlockKey> {
        match self.answering {
            Answering::Gap(key) => Some(key),
            Answering::Issue(_) | Answering::BaseMove | Answering::Rejection => None,
        }
    }
}

/// The person's answer `response` to `block` where it names a station of `line`: a rejection
/// naming one, or the answer to an issue or to a base-move question, with the station it picked.
fn sending<'a>(block: &'a Block, line: &'a Line, response: &'a Response) -> Option<Sending<'a>> {
    let (answering, station, prompt, words) = match (&block.current().body, &response.given) {
        (
            _,
            Given::Outcome {
                verdict: Verdict::Rejected,
                reason,
                station: Some(station),
            },
        ) => (
            Answering::Rejection,
            station,
            Cow::Borrowed(reason.as_deref().unwrap_or_default()),
            None,
        ),
        (Body::Question(question), Given::Answer { chosen, words, .. }) => {
            let words = (words.as_deref().map(str::trim)).filter(|words| !words.is_empty());
            if question.issue.is_some() {
                let station = super::qa::picked(line, chosen)?;
                let prompt = Cow::Borrowed(question.prompt.as_str());
                (Answering::Issue(block.key), station, prompt, words)
            } else if let Some(gap) = &question.gap {
                let (station, reason) = gaps::sent_back(line, (question, gap), chosen)?;
                (
                    Answering::Gap(block.key),
                    station,
                    Cow::Owned(reason),
                    words,
                )
            } else {
                let moved = question.base_move.as_ref()?;
                let (station, reason) = base_move::sent_back(line, moved, chosen)?;
                (Answering::BaseMove, station, Cow::Owned(reason), words)
            }
        }
        _ => return None,
    };
    let (at, _) = line.station(station)?;
    Some(Sending {
        answering,
        response,
        station,
        at,
        prompt,
        words,
    })
}

/// The issue `block` as the person answered it with `act`, with the station their answer picked
/// on `line`.
fn pick<'a>(block: &'a Block, line: &'a Line, act: &Act) -> Option<Sending<'a>> {
    (block.responses.iter())
        .filter(|response| response.act.revision == act.revision)
        .find_map(|response| sending(block, line, response))
        .filter(|sending| sending.issue().is_some())
}

/// The return the person's answers make once no block waits on them, settled with `act`: where,
/// since the Assembly's current cycle started, they answered issues with stations before the
/// Assembly's or rejected blocks naming such a station, one return, to the earliest of those
/// stations, naming each of those issues and recording each of those rejections, with their
/// prompts, the person's words and the rejections' reasons as its reason, in the order the person
/// gave them. A rejection that names the Assembly's own station goes with the return too, since
/// the return ends that station's cycle. Where an agent settles it, by withdrawing what waited,
/// the return is the person's, as the agent recorded it for them.
fn sent_back(log: &YardLog, act: &Act) -> Option<Return> {
    let assembly = log.assembly()?;
    let current = assembly.current()?;
    let (at, _) = assembly.line.station(&current.station)?;
    let line = &assembly.line;
    let mut sent: Vec<Sending> = (log.blocks())
        .filter_map(|block| query::counted(log, block).map(|response| (block, response)))
        .filter(|(_, response)| response.act.revision > current.act.revision)
        .filter_map(|(block, response)| sending(block, line, response))
        .filter(|sending| {
            sending.at < at || (sending.answering == Answering::Rejection && sending.at == at)
        })
        .collect();
    sent.sort_by_key(|sending| order(&sending.response.act, sending.response.key.key()));
    let earliest = (sent.iter())
        .min_by_key(|sending| sending.at)
        .filter(|sending| sending.at < at)?;
    let (actor, recorder) = match &act.actor {
        Actor::Agent(agent) => (
            sent.last().map(|last| last.response.act.actor.clone())?,
            Some(agent.clone()),
        ),
        person @ Actor::Person { .. } => (person.clone(), None),
    };
    Some(Return {
        key: ReturnKey::mint(),
        deed: Deed {
            act: Act {
                actor,
                ..act.clone()
            },
            channel: Some(earliest.response.channel),
            recorder,
        },
        from: current.station.clone(),
        to: earliest.station.clone(),
        reason: (sent.iter().map(Sending::text))
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
        rejections: (sent.iter())
            .filter(|sending| sending.answering == Answering::Rejection)
            .map(|sending| sending.response.key)
            .collect(),
        issues: sent.iter().filter_map(Sending::issue).collect(),
        gaps: sent.iter().filter_map(Sending::gap).collect(),
    })
}

/// Names in each return of issues of `assembly`, in turn, every issue among the blocks of
/// `stages` that the person answered with it with a station before the one it left, but those
/// another return names. A `loft` that sent the Assembly back for the first of the issues answered
/// together named that one alone, and sent it back for no other whose station no longer lay
/// before the Assembly's.
pub(crate) fn name_every_issue(assembly: &mut Assembly, stages: &[StageFile]) {
    let line = &assembly.line;
    let mut named: BTreeSet<BlockKey> = (assembly.returns.iter())
        .flat_map(|back| back.issues.iter().copied())
        .collect();
    for back in (assembly.returns.iter_mut()).filter(|back| !back.issues.is_empty()) {
        let Some((from, _)) = line.station(&back.from) else {
            continue;
        };
        let more: Vec<BlockKey> = (stages.iter().flat_map(|file| &file.blocks))
            .filter(|block| !named.contains(&block.key))
            .filter_map(|block| pick(block, line, &back.deed.act))
            .filter(|pick| pick.at < from)
            .filter_map(|pick| pick.issue())
            .collect();
        named.extend(&more);
        back.issues.extend(more);
    }
}

/// After a batch: a stage of the next station made active, where no gate ends the current
/// station, moves the Assembly there, writing Build's tasks left to do again where it moved to
/// Build; and a sub-assembly's `spec-change` view that holds its part moves it on from Specify
/// (`accept_part`).
pub(crate) fn after_write(log: &mut YardLog, inputs: &[Input], act: &Act, facts: &Facts) {
    if moved_by_stages(log, inputs, act, facts) {
        write_again_into_build(log);
    }
    accept_part(log, act, facts);
}

/// A stage of the next station made active by a batch, where no gate ends the current station,
/// moves the Assembly there. Whether it moved.
fn moved_by_stages(log: &mut YardLog, inputs: &[Input], act: &Act, facts: &Facts) -> bool {
    let mut moved = false;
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
            return false;
        };
        let (Some(current), Some((next, _))) = (at(assembly), assembly.line.station(&station))
        else {
            continue;
        };
        if next == current + 1 && assembly.line.ending_gate(current).is_none() {
            move_on(assembly, station, Ending::Stage(key.stage()), act, facts);
            moved = true;
        }
    }
    moved
}

/// Passes a sub-assembly's gate spec approved by the person's approval of its main's spec diff
/// (the Feature "Accept a sub-assembly's part in its main"), where the sub-assembly stands at the
/// station that gate ends and the batch recorded the `spec-change` view `facts` gives as holding
/// its part at the tree's state root: ends the cycle as accepted in the main, with `act`, pins
/// the view by its state root, as a passing spec approved pins the view it followed,
/// and starts the next cycle at the next station, moving the stages there for the agent of `act`
/// and writing Build's tasks left to do again there.
fn accept_part(log: &mut YardLog, act: &Act, facts: &Facts) {
    let Some(held) = &facts.part else { return };
    if base_move::move_waits(log, &facts.base).is_some() {
        return;
    }
    let Some(assembly) = log.assembly().filter(|_| log.is_sub_assembly()) else {
        return;
    };
    let Some(current) = at(assembly) else { return };
    let Some(gate) =
        (assembly.line.ending_gate(current)).filter(|gate| gate.as_str() == SPEC_APPROVED)
    else {
        return;
    };
    let stations = &assembly.line.stations;
    let (Some(ended), Some(next)) = (stations.get(current), stations.get(current + 1)) else {
        return;
    };
    let (ended, next) = (ended.id.clone(), next.id.clone());
    if super::gates::passed(log, gate) {
        return;
    }
    let Some(view) = log.find(&held.view) else {
        return;
    };
    let Body::Loft(loft) = &view.current().body else {
        return;
    };
    let viewed = (loft.view == View::SpecChange)
        .then_some(loft.recorded.state_root.as_ref())
        .flatten();
    let Some(state_root) = viewed.filter(|root| facts.state_root.as_ref() == Some(*root)) else {
        return;
    };
    let pin = Pin {
        act: act.clone(),
        view: view.key,
        state_root: state_root.clone(),
    };
    let how = Ending::Accepted(Box::new(held.accepted.clone()));
    if let Some(assembly) = log.root.assembly.as_deref_mut() {
        assembly.pins.push(pin);
        move_on(assembly, next.clone(), how, act, facts);
    }
    stages::move_stages(log, (&ended, &next), act);
    write_again_into_build(log);
}

/// Moves the Assembly as the person's answers say once no block waits on them, settled with `act`:
/// the person's answer that leaves nothing waiting, or an agent's withdrawal of what waited. While
/// a block waits, the Assembly stays where it is, whatever the answers given meanwhile. Then the
/// issues answered with stations before the Assembly's and the rejections that name such a station
/// send it back once, to the earliest of them; failing that, a passing gate that ends the current
/// station (`gates::passing`) moves it to the next, pinning the `spec-change` view a passing spec
/// approved followed. The return is made first, so an approval of a gate the return unpasses
/// passes nothing, whatever order the person gave them in.
pub(crate) fn settle(log: &mut YardLog, act: &Act, facts: &Facts) {
    if log.assembly().is_none() || !query::waiting(log).is_empty() {
        return;
    }
    if let Some(back) = sent_back(log, act) {
        let act = back.deed.act.clone();
        if let Some(assembly) = log.root.assembly.as_deref_mut() {
            send_back(assembly, back, &act, facts);
        }
        write_again_into_build(log);
        return;
    }
    // A move of the base that waits on the person passes no gate (the Feature "Follow the base").
    if base_move::move_waits(log, &facts.base).is_some() {
        return;
    }
    let Some(passed) = passed(log, act) else {
        return;
    };
    if let Some(assembly) = log.root.assembly.as_deref_mut() {
        assembly.pins.extend(passed.pin);
        move_on(assembly, passed.next.clone(), passed.how, act, facts);
    }
    let moving = stages::by_sender(log, passed.block, act);
    stages::move_stages(log, (&passed.ended, &passed.next), &moving);
    write_again_into_build(log);
}

/// A passing gate that ends the Assembly's station, as it moves the Assembly on.
struct Passed {
    /// The station the gate ends.
    ended: StationId,
    /// The station after it.
    next: StationId,
    /// The ending of the cycle at `ended`.
    how: Ending,
    /// The pin of the `spec-change` view a passing spec approved followed.
    pin: Option<Pin>,
    /// The block that serves the gate.
    block: BlockKey,
}

/// The gate that ends the Assembly's station, where it passes, with the station after it, that
/// ending and the pin of the `spec-change` view a passing spec approved followed, made with
/// `act`.
fn passed(log: &YardLog, act: &Act) -> Option<Passed> {
    let assembly = log.assembly()?;
    let current = at(assembly)?;
    let gate = assembly.line.ending_gate(current)?;
    let ended = assembly.line.stations.get(current)?.id.clone();
    let next = assembly.line.stations.get(current + 1)?.id.clone();
    let (block, response) = passing(log, gate)?;
    let pin = (gate.as_str() == SPEC_APPROVED)
        .then(|| spec_view(log, block.key))
        .flatten()
        .and_then(|(view, recorded)| {
            Some(Pin {
                act: act.clone(),
                view: view.key,
                state_root: recorded.state_root.clone()?,
            })
        });
    let how = Ending::Gate {
        gate: gate.clone(),
        approval: response.key,
    };
    Some(Passed {
        ended,
        next,
        how,
        pin,
        block: block.key,
    })
}
