//! How an Assembly moves along its line as its Yard Log changes, within the same change: the
//! person's approval of a block that serves the gate ending its station, or the agent making
//! active a stage of the next station where no gate ends the station, ends the current cycle and
//! starts the next. A gate that opens a station changes no cycle. The person sending it back, by
//! itself, or with the answers to issues and the rejections that name an earlier station, all
//! given while blocks waited on them making one return, ends the cycle as a return and starts one
//! there; the rejections that name the station it leaves go with that return too. The person's
//! answers move the Assembly only once no block waits on them. The caller
//! says what only git knows: the branch's head, and the commits made since the current cycle
//! started.

use std::collections::BTreeSet;

use super::Facts;
use super::gates::passing;
use crate::actor::act::{Act, Actor};
use crate::input::{Input, Request};
use crate::log::{Block, Given, Response, StageFile, Version, YardLog, order};
use crate::query::{self, spec_view};
use crate::record::assembly::{Assembly, Cycle, CycleEnd, Deed, Ending, Pin, Return};
use crate::record::body::{Body, Status, Verdict};
use crate::record::keys::{BlockKey, CycleKey, ReturnKey, VersionKey};
use crate::record::line::{BUILD, Line, SPEC_APPROVED, StationId};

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

/// Writes again, as it stands, each task of Build's stages that is neither done nor dropped,
/// where the cycle under way has just started at Build: its new version records that cycle and the
/// Act that started it, so that an active task goes on with the execution it had. Its time is no
/// earlier than the version it repeats, so that it is the task's latest though that version
/// carries a later time, as a write that took Yard Log's lock first or a copy merged in can leave.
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
    let at_build = |file: &StageFile| {
        matches!(&file.stage.current().body,
                 Body::Stage(stage) if stage.station.as_ref().is_some_and(|station| station.as_str() == BUILD))
    };
    for file in log.stages.iter_mut().filter(|file| at_build(file)) {
        for block in &mut file.blocks {
            let current = block.current();
            let left = matches!(&current.body, Body::Task(task) if task.state.is_unfinished());
            if !left || !of(current) {
                continue;
            }
            let (body, at) = (current.body.clone(), current.act.at.max(act.at));
            block.versions.push(Version {
                key: VersionKey::mint(),
                act: Act { at, ..act.clone() },
                arrived: None,
                body,
                cycle: Some(key),
            });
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

/// An answer of the person that names a station to send the Assembly to: an issue answered with
/// one, or a rejection that names one.
struct Sending<'a> {
    /// The issue answered; none for a rejection.
    issue: Option<BlockKey>,
    response: &'a Response,
    station: &'a StationId,
    /// The place of `station` in the line.
    at: usize,
    /// The issue's prompt, or the rejection's reason.
    prompt: &'a str,
    /// The person's own words, where they gave any.
    words: Option<&'a str>,
}

impl Sending<'_> {
    /// The issue's prompt followed by the person's own words where they gave any, or the
    /// rejection's reason.
    fn text(&self) -> String {
        match self.words {
            Some(words) => format!("{}\n\n{words}", self.prompt),
            None => self.prompt.to_owned(),
        }
    }
}

/// The person's answer `response` to `block` where it names a station of `line`: a rejection
/// naming one, or the answer to an issue, with the station it picked.
fn sending<'a>(block: &'a Block, line: &'a Line, response: &'a Response) -> Option<Sending<'a>> {
    let (issue, station, prompt, words) = match (&block.current().body, &response.given) {
        (
            _,
            Given::Outcome {
                verdict: Verdict::Rejected,
                reason,
                station: Some(station),
            },
        ) => (None, station, reason.as_deref().unwrap_or_default(), None),
        (Body::Question(question), Given::Answer { chosen, words, .. })
            if question.issue.is_some() =>
        {
            let words = (words.as_deref().map(str::trim)).filter(|words| !words.is_empty());
            let station = super::qa::picked(line, chosen)?;
            (Some(block.key), station, question.prompt.as_str(), words)
        }
        _ => return None,
    };
    let (at, _) = line.station(station)?;
    Some(Sending {
        issue,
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
        .filter(|sending| sending.issue.is_some())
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
        .filter(|sending| sending.at < at || (sending.issue.is_none() && sending.at == at))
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
            .filter(|sending| sending.issue.is_none())
            .map(|sending| sending.response.key)
            .collect(),
        issues: sent.iter().filter_map(|sending| sending.issue).collect(),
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
            .filter_map(|pick| pick.issue)
            .collect();
        named.extend(&more);
        back.issues.extend(more);
    }
}

/// After a batch: a stage of the next station made active, where no gate ends the current
/// station, moves the Assembly there, writing Build's tasks left to do again where it moved to
/// Build.
pub(crate) fn after_write(log: &mut YardLog, inputs: &[Input], act: &Act, facts: &Facts) {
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
            return;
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
    if moved {
        write_again_into_build(log);
    }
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
    let Some((next, how, pin)) = passed(log, act) else {
        return;
    };
    if let Some(assembly) = log.root.assembly.as_deref_mut() {
        assembly.pins.extend(pin);
        move_on(assembly, next, how, act, facts);
    }
    write_again_into_build(log);
}

/// The station after the Assembly's, where the gate that ends its station passes, with that
/// ending and the pin of the `spec-change` view a passing spec approved followed, made with `act`.
fn passed(log: &YardLog, act: &Act) -> Option<(StationId, Ending, Option<Pin>)> {
    let assembly = log.assembly()?;
    let current = at(assembly)?;
    let gate = assembly.line.ending_gate(current)?;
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
                commit: recorded.commit.clone(),
            })
        });
    let how = Ending::Gate {
        gate: gate.clone(),
        approval: response.key,
    };
    Some((next, how, pin))
}
