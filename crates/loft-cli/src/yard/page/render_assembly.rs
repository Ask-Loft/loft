//! An Assembly as a read gives it: where it stands, its line, and every record of its section.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use yardlog::assembly::answered::{self, Touched};
use yardlog::assembly::merge;
use yardlog::assembly::sizing::measure::Whose;
use yardlog::assembly::standing::State;
use yardlog::assembly::sub_assemblies::waits::{self, Readiness};
use yardlog::assembly::{gates, titles};
use yardlog::record::assembly::{
    Assembly, Cause, Commit, Cycle, CycleEnd, Deed, Ending, Move, NamedSub, Pause, PausedBy,
    PullRequest, Return, SplitShipped, SubEnding,
};
use yardlog::record::line::{Line, SPEC_APPROVED, StationGate};
use yardlog::write::ship::PullState;
use yardlog::{Actor, YardLog, query};

use super::put;
use super::render::{act, actor};
use super::render_spec_diff::whose_part;

/// The Assembly whose Yard Log is `log`, where it is one; `on_base` says whether its base
/// branch holds its Yard Log. It reads as paused by an interruption, since the last of its agents
/// was heard, where it is at work and all of them went unheard.
pub fn section(log: &YardLog, on_base: bool) -> Option<Value> {
    let standing = super::sessions::standing_heard(log, on_base)?;
    let assembly = standing.assembly;
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(log.root.key.to_string()));
    fields.insert("short".to_owned(), json!(log.root.key.short()));
    fields.insert("name".to_owned(), json!(assembly.name));
    fields.insert("line".to_owned(), line(&assembly.line));
    if let Some(station) = standing.station {
        fields.insert("station".to_owned(), json!(station.as_str()));
    }
    if let Some(cycle) = standing.cycle {
        fields.insert("cycle".to_owned(), json!(cycle.key.to_string()));
    }
    fields.insert("state".to_owned(), json!(standing.state.as_str()));
    fields.insert("waiting".to_owned(), json!(standing.waiting));
    let merge = (standing.merge).map(|pull| json!({ "url": pull.url, "number": pull.number }));
    put(&mut fields, "awaitsMerge", merge);
    put(
        &mut fields,
        "interrupted",
        standing.interrupted.map(|since| json!(since.to_string())),
    );
    if let Some((block, version)) = gates::intent(log) {
        let intent = json!({
            "block": block.key.to_string(),
            "id": block.id.as_str(),
            "version": version.key.to_string(),
            "number": block.number_of(version),
        });
        fields.insert("intent".to_owned(), intent);
    }
    fields.insert("gates".to_owned(), gate_states(log, &assembly.line));
    put(&mut fields, "specDiff", super::render_spec_diff::of(log));
    put(&mut fields, "parts", parts(log));
    put(&mut fields, "starts", starts(log));
    let mut cycles: Vec<Value> = assembly.cycles.iter().map(cycle).collect();
    let figures = super::render_figures::onto(log, standing.interrupted, &mut cycles);
    fields.insert("cycles".to_owned(), Value::Array(cycles));
    put(&mut fields, "figures", figures);
    let pauses: Vec<Value> = assembly.pauses.iter().map(pause).collect();
    fields.insert("pauses".to_owned(), Value::Array(pauses));
    let returns: Vec<Value> = assembly.returns.iter().map(give_return).collect();
    fields.insert("returns".to_owned(), Value::Array(returns));
    let pins: Vec<Value> = assembly
        .pins
        .iter()
        .map(|pin| {
            let mut fields = Map::new();
            fields.insert("act".to_owned(), act(&pin.act));
            fields.insert("view".to_owned(), json!(pin.view.to_string()));
            fields.insert("stateRoot".to_owned(), json!(pin.state_root));
            Value::Object(fields)
        })
        .collect();
    fields.insert("pins".to_owned(), Value::Array(pins));
    let merge_bases: Vec<Value> = (assembly.merge_bases.iter())
        .map(|kept| json!({ "act": act(&kept.act), "commit": kept.commit }))
        .collect();
    put(
        &mut fields,
        "mergeBases",
        (!merge_bases.is_empty()).then(|| json!(merge_bases)),
    );
    put(&mut fields, "qa", super::render_qa::of(log));
    endings(log, assembly, standing.state, &mut fields);
    Some(Value::Object(fields))
}

/// The parts of a main Assembly's approved spec diff (the Feature "Split the work into
/// sub-assemblies"): each sub-assembly's, by its number, its name and whether its task is
/// dropped, then the main's own, each by the keys of its nodes with what the spec diff does to
/// each; none before a spec diff is approved, nor where the intent it answers holds no split. A
/// read does not know what the base holds, so a dropped sub-assembly gives the main all its part.
fn parts(log: &YardLog) -> Option<Value> {
    let parts = yardlog::assembly::parts::approved(log, &BTreeSet::new())?;
    let nodes = |nodes: &[Touched<'_>]| -> Value {
        let nodes = nodes
            .iter()
            .map(|node| json!({ "key": node.key.to_string(), "change": node.touch.as_str() }));
        Value::Array(nodes.collect())
    };
    let entry = |whose: Whose<'_>, dropped: bool, of: &[Touched<'_>]| {
        let mut entry = whose_part(whose, dropped);
        entry.insert("nodes".to_owned(), nodes(of));
        Value::Object(entry)
    };
    let subs = parts.subs.iter().map(|part| {
        let sub = Whose::Sub {
            number: part.number,
            name: part.name,
            planned: None,
        };
        entry(sub, part.dropped, &part.nodes)
    });
    let main = entry(Whose::Main, false, &parts.main);
    Some(Value::Array(subs.chain([main]).collect()))
}

/// Each sub-assembly of the split of the main Assembly whose Yard Log is `log` that has not
/// started, once the person approved the main's plan, by its number and its name, as it stands to
/// start ([`start`]); none where no such sub-assembly is left.
fn starts(log: &YardLog) -> Option<Value> {
    let intent = answered::asked(log)?;
    let starts = answered::subs(intent).filter_map(|(number, planned)| {
        let mut entry = json!({ "subAssembly": number });
        if let Some(name) = &planned.name {
            entry["name"] = json!(name);
        }
        let Value::Object(start) = start(log, number)? else {
            return None;
        };
        entry.as_object_mut()?.extend(start);
        Some(entry)
    });
    let starts: Vec<Value> = starts.collect();
    (!starts.is_empty()).then_some(Value::Array(starts))
}

/// How the sub-assembly `number` of the split of the main Assembly whose Yard Log is `main` stands
/// to start, as a read and the page give it (the Feature "Start a sub-assembly"): its `state`,
/// `ready`, `waiting` or `blocked`, and while it waits or is blocked, the sub-assemblies it waits
/// on `on` that are neither shipped nor dropped, or that were dropped, by their numbers, with what
/// that `says`; none where it has started or ended, or the person has not approved the plan.
pub fn start(main: &YardLog, number: u32) -> Option<Value> {
    let listed = |numbers: &[u32]| {
        let intent = answered::asked(main);
        let each = numbers.iter().map(|&number| {
            let planned = intent.and_then(|intent| answered::sub(intent, number));
            match planned.and_then(|planned| planned.name.as_ref()) {
                Some(name) => format!("the sub-assembly {number} (\"{name}\")"),
                None => format!("the sub-assembly {number}"),
            }
        });
        let one = numbers.len() == 1;
        (each.collect::<Vec<_>>().join(" and "), one)
    };
    Some(match waits::readiness(main, number)? {
        Readiness::Ready => json!({ "state": "ready" }),
        Readiness::Waiting(on) => {
            let (subs, one) = listed(&on);
            let merge = if one { "merges" } else { "merge" };
            let says = format!("It starts once {subs} {merge}.");
            json!({ "state": "waiting", "on": on, "says": says })
        }
        Readiness::Blocked(on) => {
            let (subs, one) = listed(&on);
            let was = if one { "was" } else { "were" };
            let says = format!(
                "It waits on {subs}, which {was} dropped: the person drops it or has it started."
            );
            json!({ "state": "blocked", "on": on, "says": says })
        }
    })
}

/// How `assembly`, whose Yard Log is `log` and which stands in `state`, ends: each record of its
/// pull request, each move of its base where it records any, its drop, its merge or its ship on
/// its sub-assemblies' merges, and where it is shipped, when it merged, where its merge is
/// recorded, and whether a publish is recorded.
fn endings(log: &YardLog, assembly: &Assembly, state: State, fields: &mut Map<String, Value>) {
    let pulls: Vec<Value> = assembly.pulls.iter().map(pull).collect();
    fields.insert("pulls".to_owned(), Value::Array(pulls));
    let moves: Vec<Value> = assembly.moves.iter().map(give_move).collect();
    put(fields, "moves", (!moves.is_empty()).then(|| json!(moves)));
    put(
        fields,
        "shipped",
        assembly.shipped.as_ref().map(split_shipped),
    );
    if let Some(dropped) = &assembly.dropped {
        let mut drop = Map::new();
        drop.insert("act".to_owned(), act(&dropped.act));
        drop.insert("reason".to_owned(), json!(dropped.reason));
        put(&mut drop, "head", dropped.head.as_ref().map(|h| json!(h)));
        // Whether the agent recorded its pull request closed: the latest record says so.
        let closed = (assembly.pulls.last())
            .is_some_and(|pull| PullState::given(&pull.state) == Some(PullState::Closed));
        drop.insert("pullClosed".to_owned(), json!(closed));
        fields.insert("dropped".to_owned(), Value::Object(drop));
    }
    if let Some(merged) = &assembly.merged {
        let mut merge = Map::new();
        merge.insert("act".to_owned(), act(&merged.act));
        merge.insert("commit".to_owned(), json!(merged.commit));
        put(
            &mut merge,
            "mergedAt",
            merged.at.map(|at| json!(at.to_string())),
        );
        let station = merged
            .station
            .as_ref()
            .map(|station| json!(station.as_str()));
        put(&mut merge, "station", station);
        // A merge is recorded only as the agent read it from the forge.
        merge.insert("source".to_owned(), json!("forge"));
        fields.insert("merged".to_owned(), Value::Object(merge));
    }
    if state == State::Shipped {
        let shipped_at = merge(assembly).map(|(_, at)| json!(at.to_string()));
        put(fields, "shippedAt", shipped_at);
        let published = query::published_after_close(log).is_some();
        fields.insert("published".to_owned(), json!(published));
    }
}

fn line(line: &Line) -> Value {
    let stations: Vec<Value> = line
        .stations
        .iter()
        .map(|station| {
            let mut fields = Map::new();
            fields.insert("id".to_owned(), json!(station.id.as_str()));
            fields.insert("title".to_owned(), json!(titles::of_station(station)));
            match &station.gate {
                Some(StationGate::Ends(gate)) => {
                    fields.insert("ends".to_owned(), json!(gate.as_str()));
                }
                Some(StationGate::Opens(gate)) => {
                    fields.insert("opens".to_owned(), json!(gate.as_str()));
                }
                None => {}
            }
            fields.insert("roles".to_owned(), json!(station.roles));
            Value::Object(fields)
        })
        .collect();
    json!({ "name": line.name, "stations": stations })
}

/// Each gate of the line, in its order, with the station that holds it, where it stands, and
/// the approval that passed it: for a sub-assembly's gates intent agreed and spec approved, the
/// person's approval of the main's intent or spec diff, with the main's Yard Log. A sub-assembly's
/// gate spec approved that has not passed gives how its latest view at Specify compared with its
/// part.
fn gate_states(log: &YardLog, line: &Line) -> Value {
    let given: Vec<Value> = line
        .stations
        .iter()
        .filter_map(|station| Some((station, station.gate.as_ref()?.id())))
        .map(|(station, gate)| {
            let mut fields = Map::new();
            fields.insert("id".to_owned(), json!(gate.as_str()));
            fields.insert("station".to_owned(), json!(station.id.as_str()));
            fields.insert("state".to_owned(), json!(gates::state(log, gate).as_str()));
            if let Some((block, approval)) = gates::passing(log, gate) {
                let passed = json!({
                    "block": block.key.to_string(),
                    "act": act(&approval.act),
                    "channel": approval.channel.as_str(),
                });
                fields.insert("passed".to_owned(), passed);
            } else if let Some(accepted) = gates::accepted(log, gate) {
                let passed = json!({
                    "block": accepted.block.to_string(),
                    "act": act(&accepted.act),
                    "channel": accepted.channel.as_str(),
                    "main": accepted.main.to_string(),
                });
                fields.insert("passed".to_owned(), passed);
            } else if gate.as_str() == SPEC_APPROVED && log.is_sub_assembly() {
                put(&mut fields, "part", super::render_spec_diff::part(log));
            }
            Value::Object(fields)
        })
        .collect();
    Value::Array(given)
}

fn deed(deed: &Deed) -> Value {
    let mut fields = Map::new();
    fields.insert("act".to_owned(), act(&deed.act));
    put(
        &mut fields,
        "channel",
        deed.channel.map(|channel| json!(channel.as_str())),
    );
    put(
        &mut fields,
        "recordedBy",
        deed.recorder
            .as_ref()
            .map(|agent| actor(&Actor::Agent(agent.clone()))),
    );
    Value::Object(fields)
}

fn cycle(cycle: &Cycle) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(cycle.key.to_string()));
    fields.insert("station".to_owned(), json!(cycle.station.as_str()));
    fields.insert("started".to_owned(), act(&cycle.act));
    put(&mut fields, "head", cycle.head.as_ref().map(|h| json!(h)));
    put(&mut fields, "end", cycle.end.as_ref().map(cycle_end));
    Value::Object(fields)
}

fn cycle_end(end: &CycleEnd) -> Value {
    let mut fields = Map::new();
    fields.insert("how".to_owned(), json!(end.how.as_str()));
    match &end.how {
        Ending::Gate { gate, approval } => {
            fields.insert("gate".to_owned(), json!(gate.as_str()));
            fields.insert("approval".to_owned(), json!(approval.to_string()));
        }
        Ending::Stage(stage) => {
            fields.insert("stage".to_owned(), json!(stage.to_string()));
        }
        Ending::Returned(ret) => {
            fields.insert("return".to_owned(), json!(ret.to_string()));
        }
        Ending::Accepted(accepted) => {
            fields.insert("main".to_owned(), json!(accepted.main.to_string()));
            fields.insert("block".to_owned(), json!(accepted.block.to_string()));
            fields.insert("approval".to_owned(), json!(accepted.approval.to_string()));
            fields.insert("approved".to_owned(), act(&accepted.act));
            fields.insert("channel".to_owned(), json!(accepted.channel.as_str()));
        }
        Ending::Dropped | Ending::Merged => {}
    }
    fields.insert("act".to_owned(), act(&end.act));
    put(&mut fields, "head", end.head.as_ref().map(|h| json!(h)));
    let commits: Vec<Value> = end.commits.iter().map(commit).collect();
    fields.insert("commits".to_owned(), Value::Array(commits));
    Value::Object(fields)
}

fn commit(commit: &Commit) -> Value {
    let files: Vec<Value> = commit
        .files
        .iter()
        .map(|file| json!({ "path": file.path, "added": file.added, "removed": file.removed }))
        .collect();
    json!({
        "hash": commit.hash,
        "subject": commit.subject,
        "author": commit.author,
        "at": commit.at.to_string(),
        "files": files,
    })
}

fn pause(pause: &Pause) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(pause.key.to_string()));
    fields.insert("cause".to_owned(), json!(Cause::from(pause.by).as_str()));
    fields.insert("paused".to_owned(), deed(&pause.deed));
    put(
        &mut fields,
        "since",
        pause.since.map(|at| json!(at.to_string())),
    );
    put(
        &mut fields,
        "reason",
        pause.reason.as_ref().map(|r| json!(r)),
    );
    put(&mut fields, "head", pause.head.as_ref().map(|h| json!(h)));
    if let PausedBy::Main(by) = &pause.by {
        fields.insert("main".to_owned(), json!(by.main.to_string()));
        fields.insert("return".to_owned(), json!(by.back.to_string()));
    }
    if let Some(resume) = &pause.resumed {
        let mut resumed = deed(&resume.deed);
        if let Some(model) = &resume.model {
            resumed["model"] = json!(model);
        }
        fields.insert("resumed".to_owned(), resumed);
    }
    Value::Object(fields)
}

fn give_return(ret: &Return) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(ret.key.to_string()));
    fields.insert("returned".to_owned(), deed(&ret.deed));
    fields.insert("from".to_owned(), json!(ret.from.as_str()));
    fields.insert("to".to_owned(), json!(ret.to.as_str()));
    fields.insert("reason".to_owned(), json!(ret.reason));
    for (name, keys) in [
        ("rejections", strings(&ret.rejections)),
        ("issues", strings(&ret.issues)),
        ("gaps", strings(&ret.gaps)),
    ] {
        put(&mut fields, name, (!keys.is_empty()).then(|| json!(keys)));
    }
    Value::Object(fields)
}

/// Each of `keys` in words.
fn strings<T: ToString>(keys: &[T]) -> Vec<String> {
    keys.iter().map(ToString::to_string).collect()
}

/// A sub-assembly by its number, its name and, once it has started, the key of its Yard Log.
/// A sub-assembly as a main's records name it: its number, its name and, once started, its key.
pub fn named_sub(sub: &NamedSub) -> Value {
    Value::Object(sub_fields(sub))
}

fn sub_fields(sub: &NamedSub) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert("number".to_owned(), json!(sub.number));
    fields.insert("name".to_owned(), json!(sub.name));
    put(
        &mut fields,
        "key",
        sub.key.map(|key| json!(key.to_string())),
    );
    fields
}

fn give_move(moved: &Move) -> Value {
    json!({
        "act": act(&moved.act),
        "kind": "merged",
        "subAssembly": named_sub(&moved.sub),
        "commit": moved.commit,
    })
}

/// A main Assembly's ship on its sub-assemblies' merges: its Act, and each sub-assembly, in the
/// order of the split, merged with its merge commit or dropped with its reason.
pub fn split_shipped(shipped: &SplitShipped) -> Value {
    let subs = (shipped.subs.iter()).map(|ended| {
        let mut fields = sub_fields(&ended.sub);
        match &ended.how {
            SubEnding::Merged { commit } => {
                fields.insert("ended".to_owned(), json!("merged"));
                fields.insert("commit".to_owned(), json!(commit));
            }
            SubEnding::Dropped { reason } => {
                fields.insert("ended".to_owned(), json!("dropped"));
                put(&mut fields, "reason", reason.as_ref().map(|r| json!(r)));
            }
        }
        Value::Object(fields)
    });
    json!({ "act": act(&shipped.act), "subAssemblies": subs.collect::<Vec<_>>() })
}

fn pull(pull: &PullRequest) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(pull.key.to_string()));
    fields.insert("act".to_owned(), act(&pull.act));
    fields.insert("request".to_owned(), json!(pull.request.to_string()));
    fields.insert("url".to_owned(), json!(pull.url));
    fields.insert("number".to_owned(), json!(pull.number));
    fields.insert("state".to_owned(), json!(pull.state));
    put(
        &mut fields,
        "commit",
        pull.commit.as_ref().map(|c| json!(c)),
    );
    Value::Object(fields)
}
