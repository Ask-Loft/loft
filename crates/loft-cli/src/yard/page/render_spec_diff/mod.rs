//! An Assembly's spec diff as a read gives it (the Feature "Specify the intent"): the
//! `spec-change` view the person's approval of spec approved followed, or a sub-assembly's view
//! that held its part, pinned when the gate passed; while the gate is not passed, the view the
//! approval serving it follows while that approval waits on the person, though a later view was
//! recorded since, else the latest such view recorded at Specify, with its comparison with the
//! sub-assembly's part; never the agent's account of it. Everything it gives is of that one view:
//! its counts of nodes by kind, the size it measures with the flag a measure of L or XL raises, how
//! the approval that follows it answers the intent, and its blast radius apart from what it adds:
//! each node of the base revision it changes or removes, and each decision it supersedes or
//! retires.

mod answered;
mod measure;
mod named;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use yardlog::assembly::answered::touched;
use yardlog::assembly::gates;
use yardlog::log::{Block, Version};
use yardlog::record::body::{Body, Loft, View};
use yardlog::record::datum::Datum;
use yardlog::record::line::{GateId, SPEC_APPROVED};
use yardlog::{Key, YardLog};

pub use answered::{answer_names, beyond_the_intent, document_fields};
pub use measure::whose_part;
pub use named::{around, named};

/// The spec diff of the Assembly whose Yard Log is `log`, where a view gives one.
pub fn of(log: &YardLog) -> Option<Value> {
    let (block, version, pinned) = chosen(log)?;
    let loft = loft(version)?;
    let report = Value::from(&loft.report);
    let lists = lists(&report);
    let mut fields = Map::new();
    fields.insert("view".to_owned(), json!(block.key.to_string()));
    fields.insert("id".to_owned(), json!(block.id.as_str()));
    fields.insert("version".to_owned(), json!(version.key.to_string()));
    fields.insert("pinned".to_owned(), json!(pinned));
    if let Some(root) = &loft.recorded.state_root {
        fields.insert("stateRoot".to_owned(), json!(root));
    }
    // A pinned spec diff's commit is the one of the branch that holds its state root, which a read
    // of the branch's own Yard Log finds; the commit checked out when its view was recorded may
    // not hold it.
    if let Some(commit) = (loft.recorded.commit.as_ref()).filter(|_| !pinned) {
        fields.insert("commit".to_owned(), json!(commit));
    }
    fields.insert(
        "unchanged".to_owned(),
        json!(lists.iter().all(Vec::is_empty)),
    );
    fields.insert("counts".to_owned(), counts(&lists));
    let sent = answered::sent(log);
    let following = answered::following(log, sent, block);
    measure::onto(&mut fields, log, &loft.report, following);
    fields.insert("blastRadius".to_owned(), blast_radius(&lists, &report));
    if let Some(answered) = answered::of(log, sent) {
        fields.insert("answered".to_owned(), answered);
    }
    Some(Value::Object(fields))
}

/// The nodes and decisions the spec diff [`of`] gives adds, changes and removes, as the lists
/// `added`, `changed` and `removed`, each entry by its key, label, kind and name (the Feature
/// "Start each station from its inputs").
pub fn nodes(log: &YardLog) -> Option<Value> {
    let (_, version, _) = chosen(log)?;
    let [added, changed, removed] = lists(&Value::from(&loft(version)?.report));
    Some(json!({ "added": added, "changed": changed, "removed": removed }))
}

/// The key of each node and decision the spec diff [`of`] gives adds, changes or removes; none
/// where no view gives one.
pub fn node_keys(log: &YardLog) -> Option<BTreeSet<Key>> {
    let (_, version, _) = chosen(log)?;
    Some(keys(&loft(version)?.report).collect())
}

/// The comparison of a sub-assembly's latest `spec-change` view at Specify with its part of its
/// main's approved spec diff, as the view recorded it (the Feature "Accept a sub-assembly's part
/// in its main"); none for a view that recorded none.
pub fn part(log: &YardLog) -> Option<Value> {
    let (_, version) = latest_at_specify(log)?;
    let Datum::Map(fields) = &loft(version)?.report else {
        return None;
    };
    let (_, part) = fields.iter().find(|(name, _)| name == "part")?;
    Some(Value::from(part))
}

/// The view of the spec diff and its version: the one pinned as spec approved passed, while the
/// gate stands passed, by the person's approval or, for a sub-assembly, by their approval of its
/// main's spec diff; else the one the approval serving the gate follows while it waits on the
/// person, which they decide, though a later view was recorded since; else the latest at Specify,
/// where a return has the person decide it again; with whether it is pinned.
fn chosen(log: &YardLog) -> Option<(&Block, &Version, bool)> {
    let gate = GateId::parse(SPEC_APPROVED).ok()?;
    let pin = (gates::passed(log, &gate))
        .then(|| gates::latest_pin(log))
        .flatten();
    if let Some(pin) = pin {
        let (block, version) = gates::pinned_view(log, pin)?;
        Some((block, version, true))
    } else {
        let (block, version) = answered::waiting_view(log).or_else(|| latest_at_specify(log))?;
        Some((block, version, false))
    }
}

/// Each spec diff the person approved, in the order the gate passed (the Feature "Count an
/// Assembly's cycles"): its view, its state root and its counts of nodes by kind; and for each
/// after the first, the nodes it adds, changes or removes that the first did not.
pub fn approved(log: &YardLog) -> Value {
    let pins = log
        .assembly()
        .map_or(&[][..], |assembly| &assembly.pins[..]);
    let diffs: Vec<(String, [Vec<Value>; 3])> = pins
        .iter()
        .filter_map(|pin| {
            let (block, version) = gates::pinned_view(log, pin)?;
            let report = Value::from(&loft(version)?.report);
            Some((block.key.to_string(), lists(&report)))
        })
        .collect();
    let first: Vec<&Value> = (diffs.first().into_iter())
        .flat_map(|(_, lists)| lists.iter().flatten())
        .map(|entry| &entry["key"])
        .collect();
    let given: Vec<Value> = pins
        .iter()
        .zip(&diffs)
        .enumerate()
        .map(|(place, (pin, (view, lists)))| {
            let mut fields = json!({
                "view": view,
                "stateRoot": pin.state_root,
                "counts": counts(lists),
            });
            if place > 0 {
                let grew: Vec<&Value> = (lists.iter().flatten())
                    .filter(|entry| !first.contains(&&entry["key"]))
                    .collect();
                fields["grew"] = json!(grew);
            }
            fields
        })
        .collect();
    Value::Array(given)
}

/// The key of each node and decision of the spec diff the person last approved, in the order its
/// report lists them (the Feature "Label a shipped Assembly"); none before the gate spec approved
/// passed.
pub fn approved_nodes(log: &YardLog) -> Vec<Key> {
    let pinned = gates::latest_pin(log)
        .and_then(|pin| gates::pinned_view(log, pin))
        .and_then(|(_, version)| loft(version));
    pinned.map_or_else(Vec::new, |loft| keys(&loft.report).collect())
}

/// The key of each node and decision the report of a `spec-change` view adds, changes or removes,
/// in the order it lists them.
fn keys(report: &Datum) -> impl Iterator<Item = Key> + '_ {
    touched(report).into_iter().map(|node| node.key)
}

/// The nodes and decisions a `spec-change` view's report adds, changes and removes, compared
/// with the base revision.
fn lists(report: &Value) -> [Vec<Value>; 3] {
    let base = &report["status"]["base"];
    ["added", "changed", "removed"].map(|list| listed(&base[list]))
}

/// The report of a `spec-change` view, where the version is one.
fn loft(version: &Version) -> Option<&Loft> {
    match &version.body {
        Body::Loft(loft) if loft.view == View::SpecChange => Some(loft),
        _ => None,
    }
}

/// The latest `spec-change` view recorded in a stage of Specify, the station the gate spec
/// approved ends, by its current version's Act.
fn latest_at_specify(log: &YardLog) -> Option<(&Block, &Version)> {
    let line = &log.assembly()?.line;
    let (_, specify) = line.station_of_gate(&GateId::parse(SPEC_APPROVED).ok()?)?;
    let specify = &specify.id;
    log.stages
        .iter()
        .filter(|file| log.station_of(file.stage.key) == Some(specify))
        .flat_map(|file| &file.blocks)
        .filter_map(|block| {
            let version = block.current();
            loft(version).map(|_| (block, version))
        })
        .max_by_key(|(_, version)| (version.act.at, version.act.revision))
}

/// The entries of one list of the base comparison: each node or decision as the blast radius
/// names it, by its key, label, kind and name.
fn listed(list: &Value) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|entry| {
            json!({
                "key": entry["key"],
                "label": entry["label"],
                "kind": entry["kind"],
                "name": entry["name"],
            })
        })
        .collect()
}

/// The nodes the spec diff adds, changes and removes, for each kind of node.
fn counts(lists: &[Vec<Value>; 3]) -> Value {
    let mut by_kind: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    for (place, list) in lists.iter().enumerate() {
        for entry in list {
            let kind = entry["kind"].as_str().unwrap_or_default().to_owned();
            by_kind.entry(kind).or_default()[place] += 1;
        }
    }
    let counts: Vec<Value> = by_kind
        .into_iter()
        .map(|(kind, [added, changed, removed])| {
            json!({"kind": kind, "added": added, "changed": changed, "removed": removed})
        })
        .collect();
    Value::Array(counts)
}

/// What the spec diff does to what the base revision holds: the nodes it changes and removes, and
/// the decisions it supersedes, each with its successor, and retires.
fn blast_radius(lists: &[Vec<Value>; 3], report: &Value) -> Value {
    let [added, changed, removed] = lists;
    let decisions = report["graph"]["decisions"].as_array().cloned();
    let became = |state: &str| -> Vec<&Value> {
        decisions
            .iter()
            .flatten()
            .filter(|entry| entry["state"] == state && entry["stateWas"] != state)
            .collect()
    };
    let named = |key: &Value| {
        added
            .iter()
            .chain(changed)
            .find(|entry| &entry["key"] == key)
            .map_or_else(|| json!({"key": key}), Clone::clone)
    };
    let decision = |entry: &Value| {
        json!({"key": entry["key"], "label": entry["label"], "kind": "decision",
               "name": entry["name"]})
    };
    let superseded: Vec<Value> = became("superseded")
        .into_iter()
        .map(|entry| {
            let mut listed = decision(entry);
            listed["by"] = named(&entry["successor"]);
            listed
        })
        .collect();
    let retired: Vec<Value> = became("retired").into_iter().map(decision).collect();
    json!({
        "changed": changed,
        "removed": removed,
        "superseded": superseded,
        "retired": retired,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{blast_radius, listed};

    #[test]
    fn a_decision_the_spec_diff_supersedes_is_listed_with_the_decision_that_supersedes_it() {
        let base = json!({
            "added": [{"key": "d2", "label": null, "kind": "decision", "name": "Use a database"}],
            "changed": [{"key": "d1", "label": "ADR-1", "kind": "decision", "name": "Use a file"},
                        {"key": "d3", "label": "ADR-3", "kind": "decision", "name": "Old"}],
            "removed": [],
        });
        let lists = ["added", "changed", "removed"].map(|list| listed(&base[list]));
        let report = json!({"graph": {"decisions": [
            {"key": "d1", "label": "ADR-1", "name": "Use a file", "state": "superseded",
             "stateWas": "accepted", "successor": "d2"},
            {"key": "d2", "label": null, "name": "Use a database", "state": "accepted"},
            {"key": "d3", "label": "ADR-3", "name": "Old", "state": "superseded",
             "stateWas": "superseded", "successor": "d2"},
        ]}});
        let radius = blast_radius(&lists, &report);
        assert_eq!(
            radius["superseded"],
            json!([{"key": "d1", "label": "ADR-1", "kind": "decision", "name": "Use a file",
                    "by": {"key": "d2", "label": null, "kind": "decision",
                           "name": "Use a database"}}])
        );
        assert_eq!(radius["retired"], json!([]));
        assert_eq!(radius["changed"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_decision_the_spec_diff_retires_is_listed_as_retired_and_one_retired_before_is_not() {
        let base = json!({
            "added": [],
            "changed": [{"key": "d1", "label": "ADR-1", "kind": "decision", "name": "Use a file"},
                        {"key": "d3", "label": "ADR-3", "kind": "decision", "name": "Old"}],
            "removed": [],
        });
        let lists = ["added", "changed", "removed"].map(|list| listed(&base[list]));
        let report = json!({"graph": {"decisions": [
            {"key": "d1", "label": "ADR-1", "name": "Use a file", "state": "retired",
             "stateWas": "accepted"},
            {"key": "d3", "label": "ADR-3", "name": "Old", "state": "retired",
             "stateWas": "retired"},
        ]}});
        let radius = blast_radius(&lists, &report);
        assert_eq!(
            radius["retired"],
            json!([{"key": "d1", "label": "ADR-1", "kind": "decision", "name": "Use a file"}])
        );
        assert_eq!(radius["superseded"], json!([]));
    }
}
