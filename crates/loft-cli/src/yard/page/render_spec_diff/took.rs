//! What a sub-assembly took from its main, as a read gives it (the Feature "See what a
//! sub-assembly took from its main"): the main, by its key, its name and its branch; the person's
//! approval of the main's spec diff, with who gave it and when, its title and its answer numbered
//! by the sub-assembly's own aims; the main's view that holds that spec diff, by its key, its
//! version and the state root that pins it, with its report narrowed to the part and the nodes
//! above the part's nodes; and each criterion the part adds or changes, with the tasks of the
//! sub-assembly's Build that serve it, its Requirement or its Feature. While the sub-assembly's own
//! gate spec approved does not stand passed, from its start and once the main's revised spec diff
//! changed its part, its spec diff is that part as the main's view holds it.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use yardlog::YardLog;
use yardlog::assembly::{gates, parts};
use yardlog::log::{Block, Version};
use yardlog::record::answer::Answer;
use yardlog::record::assembly::Accepted;
use yardlog::record::body::{Body, TaskState, View};
use yardlog::record::line::BUILD;

use super::{blast_radius, counts, lists, loft};
use crate::yard::page::render::{act, answer_fields};
use crate::yard::page::views;

/// Gives the Assembly `assembly` of the sub-assembly whose Yard Log is `sub` what it took from its
/// main, whose Yard Log is `main`, and its part as its spec diff while its own gate spec approved
/// does not stand passed; nothing where the main gives it no part, as before the person approved
/// the main's spec diff, or since they sent the main back.
pub fn put(sub: &YardLog, main: &YardLog, assembly: &mut Value) {
    let Ok(taken) = parts::taken(main, sub) else {
        return;
    };
    let pinned = gates::latest_pin(main).and_then(|pin| gates::pinned_view(main, pin));
    let Some((view, version)) = pinned else {
        return;
    };
    let Some(loft) = loft(version) else { return };
    let keys: BTreeSet<String> = (taken.part.nodes.iter())
        .map(|node| node.key.to_string())
        .collect();
    let whole = Value::from(&loft.report);
    let mut report = narrowed(&whole, &keys);
    views::count(&mut report, View::SpecChange);
    if gates::standing_pin(sub).is_none() {
        assembly["specDiff"] = spec_diff(sub, &report, (view, version), taken.state_root);
    }
    let main_named = json!({
        "key": main.root.key.to_string(),
        "name": main.assembly().map(|main| &main.name),
        "branch": main.root.branch,
    });
    let answer = parts::answer_for(main, sub);
    assembly["took"] = json!({
        "main": main_named,
        "approval": approval(main, &taken.accepted, answer.as_ref()),
        "view": view.key.to_string(),
        "version": version.key.to_string(),
        "stateRoot": taken.state_root,
        "criteria": criteria(sub, &whole, &keys),
        "report": report,
    });
}

/// The person's approval `accepted` of the spec diff of the main whose Yard Log is `main`: its
/// block, who gave it and when, through what, its title and `answer`, the main's answer as the
/// sub-assembly numbers its points.
fn approval(main: &YardLog, accepted: &Accepted, answer: Option<&Answer>) -> Value {
    let mut fields = Map::new();
    fields.insert("block".to_owned(), json!(accepted.block.to_string()));
    fields.insert("act".to_owned(), act(&accepted.act));
    fields.insert("channel".to_owned(), json!(accepted.channel.as_str()));
    if let Some((_, block)) = main.block(accepted.block)
        && let Body::Approval(approval) = &block.current().body
    {
        fields.insert("title".to_owned(), json!(approval.title));
    }
    fields.extend(answer.map(answer_fields).unwrap_or_default());
    Value::Object(fields)
}

/// The spec diff of the sub-assembly whose Yard Log is `sub` as its part, `report`, of the main's
/// view `view` gives it: by that view, its version and the state root `root` that pins it in the
/// main, with its counts and its blast radius, and the intent its answer answers, the
/// sub-assembly's own.
fn spec_diff(
    sub: &YardLog,
    report: &Value,
    (view, version): (&Block, &Version),
    root: &str,
) -> Value {
    let lists = lists(report);
    let mut fields = json!({
        "view": view.key.to_string(),
        "id": view.id.as_str(),
        "version": version.key.to_string(),
        "pinned": false,
        "stateRoot": root,
        "unchanged": lists.iter().all(Vec::is_empty),
        "counts": counts(&lists),
        "blastRadius": blast_radius(&lists, report),
    });
    if let Some((intent, agreed)) = gates::intent(sub) {
        fields["answered"] = json!({
            "beyond": [],
            "intent": {"block": intent.key.to_string(), "version": agreed.key.to_string()},
        });
    }
    fields
}

/// The report `whole` of the main's view narrowed to the part whose nodes' keys are `keys`: what
/// it holds of them, compared with the base revision and in the graph, with the nodes above them
/// and the edges between the nodes it keeps.
fn narrowed(whole: &Value, keys: &BTreeSet<String>) -> Value {
    let graph = &whole["graph"];
    let drawn = above(graph, keys);
    let among = |list: &Value, keys: &BTreeSet<String>| -> Value {
        let held = |entry: &&Value| entry["key"].as_str().is_some_and(|key| keys.contains(key));
        Value::Array(entries(list).filter(held).cloned().collect())
    };
    let joins = |edge: &&Value| {
        [&edge["from"], &edge["to"]]
            .iter()
            .all(|end| end.as_str().is_some_and(|key| drawn.contains(key)))
    };
    let base = &whole["status"]["base"];
    json!({
        "graph": {
            "diff": among(&graph["diff"], keys),
            "nodes": among(&graph["nodes"], &drawn),
            "edges": Value::Array(entries(&graph["edges"]).filter(joins).cloned().collect()),
            "decisions": among(&graph["decisions"], keys),
        },
        "status": {"base": {
            "added": among(&base["added"], keys),
            "changed": among(&base["changed"], keys),
            "removed": among(&base["removed"], keys),
            "revision": base["revision"],
            "commit": base["commit"],
        }},
    })
}

/// The keys `keys` and those of each node above one of them in `graph`.
fn above(graph: &Value, keys: &BTreeSet<String>) -> BTreeSet<String> {
    let mut drawn = keys.clone();
    for key in keys {
        drawn.extend(upward(graph, key).skip(1).map(|node| node.0.to_owned()));
    }
    drawn
}

/// The node `key` of `graph` and each node above it, nearest first, each by its key and its kind.
fn upward<'a>(graph: &'a Value, key: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let node = |key: &str| entries(&graph["nodes"]).find(|node| node["key"] == key);
    let mut at = node(key);
    let mut seen = BTreeSet::new();
    std::iter::from_fn(move || {
        let found = at.take()?;
        let key = found["key"].as_str()?;
        if !seen.insert(key) {
            return None;
        }
        at = found["parent"].as_str().and_then(node);
        Some((key, found["kind"].as_str().unwrap_or_default()))
    })
}

/// Each criterion of the part whose nodes' keys are `keys` that the main's view, whose report is
/// `whole`, adds or changes, with the id of each task of Build of the sub-assembly whose Yard Log
/// is `sub` that builds it: one not dropped that serves it, its Requirement or its Feature.
fn criteria(sub: &YardLog, whole: &Value, keys: &BTreeSet<String>) -> Value {
    let tasks: Vec<(&str, Vec<String>)> = (sub.blocks())
        .filter(|block| {
            sub.station_of(block.key)
                .is_some_and(|at| at.as_str() == BUILD)
        })
        .filter_map(|block| match &block.current().body {
            Body::Task(task) if task.state != TaskState::Dropped => {
                let serves = task.serves.iter().map(ToString::to_string).collect();
                Some((block.id.as_str(), serves))
            }
            _ => None,
        })
        .collect();
    let graph = &whole["graph"];
    let changed = entries(&graph["diff"]).filter(|entry| {
        entry["kind"] == "criterion"
            && entry["change"] != "removed"
            && entry["key"].as_str().is_some_and(|key| keys.contains(key))
    });
    let given = changed.filter_map(|entry| {
        let key = entry["key"].as_str()?;
        let mut line = Vec::new();
        for (at, kind) in upward(graph, key) {
            line.push(at.to_owned());
            if kind == "feature" {
                break;
            }
        }
        let builds = (tasks.iter())
            .filter(|(_, serves)| serves.iter().any(|served| line.contains(served)))
            .map(|(id, _)| *id);
        Some(json!({ "key": key, "tasks": builds.collect::<Vec<_>>() }))
    });
    Value::Array(given.collect())
}

/// The entries of the list `list`, none where it is no list.
fn entries(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}
