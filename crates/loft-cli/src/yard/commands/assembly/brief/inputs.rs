//! The sections of a station's brief that give what it takes from the stations before it: Intent
//! the Assembly's name, Specify the intent as the person agreed it, and for a sub-assembly its part
//! of its main's approved spec diff, Build the spec diff they approved, a main's by its parts, QA
//! that spec diff with the tasks Build did and the checks declared, and Ship QA's proof with the
//! last run of each of its checks and the delivery steps left to take.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;
use yardlog::YardLog;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::parts::{Part, Parts};
use yardlog::assembly::{gates, parts, qa};
use yardlog::log::{Block, Version};
use yardlog::record::assembly::Assembly;
use yardlog::record::body::{Approval, Body, TaskState};
use yardlog::record::line::{BUILD, ORDER, QA, SHIP, SPECIFY, Station};

use super::points;
use crate::yard::branch::Branch;
use crate::yard::page::{render_qa, render_spec_diff};
use crate::yard::session::guard::pinned::{self, Held};

/// The sections of the inputs `station` takes from the stations before it, for the Assembly in
/// the directory `tree` of `branch`.
pub(super) fn of(
    log: &YardLog,
    assembly: &Assembly,
    station: &Station,
    (tree, branch): (&Path, &Branch),
) -> Vec<String> {
    match station.id.as_str() {
        ORDER => vec![format!("## The request\n\n{}", assembly.name)],
        SPECIFY if log.is_sub_assembly() => vec![intent(log), part(log, branch)],
        SPECIFY => vec![intent(log)],
        BUILD => {
            let parts = parts::approved(log, &BTreeSet::new());
            vec![spec_diff(log, (tree, branch), parts.as_ref())]
        }
        QA => vec![
            spec_diff(log, (tree, branch), None),
            done_tasks(log),
            declared(log),
        ],
        SHIP => {
            let proved = vec![proof(log), last_runs(log)];
            proved.into_iter().chain(delivery(log)).collect()
        }
        _ => Vec::new(),
    }
}

/// The version of an approval the person approved.
fn approval<'a>(approved: Option<(&'a Block, &'a Version)>) -> Option<&'a Approval> {
    approved.and_then(|(_, version)| match &version.body {
        Body::Approval(approval) => Some(approval),
        _ => None,
    })
}

/// The intent as the person agreed it; for a sub-assembly, the main's intent with the aims the
/// split gives the sub-assembly.
fn intent(log: &YardLog) -> String {
    let agreed = approval(gates::intent(log)).map(points::intent);
    let heading = if log.is_sub_assembly() {
        "The intent the person agreed in the main Assembly, with this sub-assembly's aims"
    } else {
        "The intent the person agreed"
    };
    format!(
        "## {heading}\n\n{}",
        agreed
            .unwrap_or_else(|| "No intent was agreed: read Intent's stage in Yard Log.".to_owned())
    )
}

/// A sub-assembly's part of its main's approved spec diff, which it brings onto its branch at
/// Specify (the Feature "Accept a sub-assembly's part in its main"): each node by what the spec
/// diff does to it, its kind, its key and its name, the state root the main's spec diff was pinned
/// at and the commit of the main's branch that holds it; or why the part could not be read.
fn part(log: &YardLog, branch: &Branch) -> String {
    let heading = "## This sub-assembly's part of the main Assembly's approved spec diff";
    let main = branch.main_of(log);
    let taken = (main.as_ref().map_err(String::clone)).and_then(|(main_on, main)| {
        let taken = parts::taken(main, log).map_err(|why| why.to_string())?;
        Ok((main_on, main, taken))
    });
    let (main_on, main, taken) = match taken {
        Ok(taken) => taken,
        Err(why) => return format!("{heading}\n\nThe part could not be read: {why}."),
    };
    let (root, on) = (taken.state_root, &main.root.branch);
    let held = pinned::holding(main_on, &main.root.base, root);
    let at = held_by(&held, &format!("the main's branch `{on}`"));
    // Only a commit found is named, for the agent to read the part from.
    let bring = match &held {
        Ok(Some(commit)) => format!(
            "Write it onto the tree with `loft yard assembly part`, which brings each node of it as \
             it stands at that commit, present or removed, and leaves every other node as the base \
             holds it (`git show {commit}:spec/<path>` gives a file there)"
        ),
        Ok(None) => "Its part is read once the main commits its `spec/` at that state: wait for \
                     that commit, then bring each node of it onto the branch as it stands there, \
                     present or removed, with `loft yard assembly part`"
            .to_owned(),
        Err(_) => "Once git can search the main's branch, bring each node of the part onto the \
                   branch as the commit that holds that state has it, present or removed, with \
                   `loft yard assembly part`"
            .to_owned(),
    };
    let nodes: Vec<String> = (taken.part.nodes.iter())
        .map(|node| {
            let (touch, kind) = (node.touch.as_str(), node.kind);
            format!("- {touch} {kind} `{}`: {}", node.key, node.name)
        })
        .collect();
    format!(
        "{heading}\n\nThe person approved the main Assembly's spec diff, and with it this part. It \
         was pinned at the state root `{root}`, {at}. {bring}, change nothing else under `spec/`, \
         and then record a `spec-change` view. Where the view holds the part and nothing else, the gate \
         spec approved passes by the person's approval of the main's spec diff, and nothing is \
         sent to them. A change of the part goes through the main's Specify.\n\n{}",
        nodes.join("\n")
    )
}

/// What holds a pinned state root on the branch `whose` names, as `held` says: the commit found,
/// no commit yet, or why git could not search the branch.
fn held_by(held: &Held, whose: &str) -> String {
    match held {
        Ok(Some(commit)) => format!("which the commit `{commit}` of {whose} holds"),
        Ok(None) => format!("which no commit of {whose} holds yet"),
        Err(why) => format!("for which git could not search {whose}: {why}"),
    }
}

/// What the brief says after the nodes of a spec diff, for the agent to find each of them.
const FOUND: &str = "`loft find <key>` names where each is written, and `loft status` compares \
                     the tree with the base revision.";

/// The spec diff the person approved, as it was pinned, with each node and decision it adds,
/// changes or removes, or by `parts`, the parts of a main Assembly's spec diff, where they are
/// given; or with its answer to the intent where it changes nothing. A pinned spec diff names the
/// commit of `branch`, the Assembly's, that holds its state root, or says that none holds it.
fn spec_diff(log: &YardLog, (tree, branch): (&Path, &Branch), parts: Option<&Parts>) -> String {
    let (Some(diff), Some(nodes)) = (render_spec_diff::of(log), render_spec_diff::nodes(log))
    else {
        return "## The spec diff the person approved\n\nNo `spec-change` view was recorded at \
                Specify, so there is no spec diff: read Specify's stage in Yard Log."
            .to_owned();
    };
    let at = |name: &str| diff[name].as_str().map(|text| format!("`{text}`"));
    let root = at("stateRoot").unwrap_or_else(|| "unrecorded".to_owned());
    let pinned = if diff["pinned"] == true {
        let held = match diff["stateRoot"].as_str() {
            Some(root) => pinned::holding(branch, &log.root.base, root),
            None => Ok(None),
        };
        let held = held_by(&held, "the branch");
        format!("Pinned when spec approved passed, at the state root {root}, {held}.")
    } else {
        format!(
            "Not pinned yet: the latest view at Specify, at the state root {root} and the commit \
             {}.",
            at("commit").unwrap_or_else(|| "unrecorded".to_owned())
        )
    };
    let mut lines = vec!["## The spec diff the person approved".to_owned(), pinned];
    let mut whole = listed(&nodes, |_| true);
    if whole.is_empty() {
        let approved = approval(gates::spec_approval(log));
        lines.push(match approved.map(|held| points::answer(log, tree, held)) {
            Some(text) => format!(
                "It changes nothing: the work builds on the specification as it stands, as the \
                 approval the person approved says.\n\n{text}"
            ),
            None => "It changes nothing.".to_owned(),
        });
    } else if let Some(parts) = parts {
        lines.extend(parted(parts, &nodes));
    } else {
        whole.push(FOUND.to_owned());
        lines.push(whole.join("\n"));
    }
    lines.join("\n\n")
}

/// The line of each node and decision of the spec diff's lists `nodes` whose key `kept` keeps.
fn listed(nodes: &Value, kept: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines = Vec::new();
    for list in ["added", "changed", "removed"] {
        for entry in nodes[list].as_array().into_iter().flatten() {
            if kept(entry["key"].as_str().unwrap_or_default()) {
                lines.push(node_line(list, entry));
            }
        }
    }
    lines
}

/// A main Assembly's spec diff by its parts `parts`, whose nodes and decisions the spec diff's
/// lists `nodes` give (the Feature "Start each station from its inputs"): how many nodes and
/// decisions each sub-assembly's part adds, changes and removes, since the sub-assembly builds it,
/// and the main's own part node by node, since the main builds it.
fn parted(parts: &Parts, nodes: &Value) -> Vec<String> {
    let mut table = vec![
        "| Sub-assembly | Adds | Changes | Removes |".to_owned(),
        "| --- | --- | --- | --- |".to_owned(),
    ];
    table.extend(parts.subs.iter().map(counted));
    let own: BTreeSet<String> = (parts.main.iter())
        .map(|node| node.key.to_string())
        .collect();
    let mut owned = listed(nodes, |key| own.contains(key));
    if owned.is_empty() {
        owned.push("It holds no node or decision of the spec diff.".to_owned());
    } else {
        owned.push(FOUND.to_owned());
    }
    vec![
        "Each sub-assembly of the split builds its part in an Assembly of its own:".to_owned(),
        table.join("\n"),
        format!(
            "The main's own part, which this Assembly builds:\n\n{}",
            owned.join("\n")
        ),
        "A read of the main gives each part by the keys of its nodes, as `yardLog.assembly.parts` \
         of `loft yard read --format json`: name them in the `serves` of each sub-assembly's task."
            .to_owned(),
    ]
}

/// The row of the sub-assembly whose part is `part`: its number, its name and the numbers of
/// nodes and decisions its part adds, changes and removes.
fn counted(part: &Part) -> String {
    let name = (part.name)
        .map(|name| format!(", {}", name.replace('|', "\\|")))
        .unwrap_or_default();
    let dropped = if part.dropped {
        " (dropped: the main builds its part)"
    } else {
        ""
    };
    let [added, changed, removed] = [Touch::Added, Touch::Changed, Touch::Removed].map(|touch| {
        let of = |decisions: bool| {
            (part.nodes.iter())
                .filter(|node| node.touch == touch && (node.kind == "decision") == decisions)
                .count()
        };
        format!(
            "{} and {}",
            many(of(false), "node"),
            many(of(true), "decision")
        )
    });
    let number = part.number;
    format!("| {number}{name}{dropped} | {added} | {changed} | {removed} |")
}

/// `count` of `what`, in the singular for one.
fn many(count: usize, what: &str) -> String {
    if count == 1 {
        format!("1 {what}")
    } else {
        format!("{count} {what}s")
    }
}

/// The line of a node or decision `entry` the spec diff lists as `list`.
fn node_line(list: &str, entry: &Value) -> String {
    let label = entry["label"]
        .as_str()
        .map(|label| format!(" {label}"))
        .unwrap_or_default();
    format!(
        "- {list} {}{label} `{}`: {}",
        entry["kind"].as_str().unwrap_or("node"),
        entry["key"].as_str().unwrap_or_default(),
        entry["name"].as_str().unwrap_or_default()
    )
}

/// The tasks done at Build, each with the commit that completed it.
fn done_tasks(log: &YardLog) -> String {
    let lines: Vec<String> = at_station(log, BUILD)
        .filter_map(|body| match body {
            Body::Task(task) if task.state == TaskState::Done => Some(match &task.commit {
                Some(commit) => format!("- {}: completed in the commit `{commit}`", task.title),
                None => format!("- {}: no commit recorded", task.title),
            }),
            _ => None,
        })
        .collect();
    let listed = if lines.is_empty() {
        "Build recorded no task done.".to_owned()
    } else {
        lines.join("\n")
    };
    format!("## The tasks Build did\n\n{listed}")
}

/// The steps the project takes to deliver the change, which QA wrote as tasks of the Ship stage
/// and the person approved with the ship request: each not yet done or dropped. None where there
/// is none.
fn delivery(log: &YardLog) -> Option<String> {
    let steps: Vec<String> = at_station(log, SHIP)
        .filter_map(|body| match body {
            Body::Task(task) if !matches!(task.state, TaskState::Done | TaskState::Dropped) => {
                Some(format!("- {}: {}", task.title, task.state.as_str()))
            }
            _ => None,
        })
        .collect();
    (!steps.is_empty()).then(|| {
        format!(
            "## The delivery steps the person approved\n\nEach is a task of the `ship` stage: \
             work them in this order, one active at a time, and finish each before you record the \
             merge.\n\n{}",
            steps.join("\n")
        )
    })
}

/// The checks declared at Build or QA, each once: in any version of their stages, since a
/// stage's later version, such as the one that marks it done, need not repeat them.
fn declared(log: &YardLog) -> String {
    let mut checks: Vec<&str> = Vec::new();
    let stages = (log.stages.iter()).filter(|file| {
        (log.station_of(file.stage.key)).is_some_and(|at| [BUILD, QA].contains(&at.as_str()))
    });
    let all = (stages.flat_map(|file| file.stage.ordered()))
        .filter_map(|version| match &version.body {
            Body::Stage(stage) => Some(&stage.checks),
            _ => None,
        })
        .flatten();
    for check in all {
        if !checks.contains(&check.as_str()) {
            checks.push(check);
        }
    }
    let listed = if checks.is_empty() {
        "None is declared yet: declare QA's checks as the project's agent guide names them."
            .to_owned()
    } else {
        (checks.iter())
            .map(|check| format!("- `{check}`"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!("## The checks declared\n\n{listed}")
}

/// The current body of each stage of `station`, and of each block in them.
fn at_station<'a>(log: &'a YardLog, station: &'a str) -> impl Iterator<Item = &'a Body> {
    (log.stages.iter())
        .filter(move |file| {
            log.station_of(file.stage.key)
                .is_some_and(|at| at.as_str() == station)
        })
        .flat_map(|file| std::iter::once(&file.stage).chain(&file.blocks))
        .map(|block| &block.current().body)
}

/// QA's proof: each criterion the branch adds or changes, as QA's last `trace` view gives it, and
/// whether it passes.
fn proof(log: &YardLog) -> String {
    let proof = render_qa::of(log).map_or(Value::Null, |qa| qa["proof"].clone());
    let mut parts = Vec::new();
    if let Some(note) = proof["note"].as_str() {
        parts.push(note.to_owned());
    }
    if let Some(criteria) = proof["criteria"]
        .as_array()
        .filter(|items| !items.is_empty())
    {
        let listed = (criteria.iter())
            .map(|criterion| {
                let label = criterion["label"]
                    .as_str()
                    .map(|l| format!(" {l}"))
                    .unwrap_or_default();
                let passes = if criterion["passes"] == true {
                    "passes"
                } else {
                    "does not pass"
                };
                let tests = criterion["tests"].as_array().map_or(&[][..], Vec::as_slice);
                let marked = tests.iter().filter(|test| test["onDemand"] == true).count();
                let note = if marked == 0 {
                    String::new()
                } else if marked == tests.len() {
                    format!(" (all marked on demand, {marked} total, no individual results)")
                } else {
                    format!(" ({marked} of {} tests marked on demand)", tests.len())
                };
                format!(
                    "- criterion{label} `{}`: {}: {passes}{note}",
                    criterion["key"].as_str().unwrap_or_default(),
                    criterion["name"].as_str().unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        parts.push(listed);
    }
    if parts.is_empty() {
        parts.push("QA recorded no proof.".to_owned());
    }
    format!("## QA's proof\n\n{}", parts.join("\n\n"))
}

/// The last run in QA's last cycle of each check declared there, with its exit code.
fn last_runs(log: &YardLog) -> String {
    let lines: Vec<String> = (qa::declared(log).into_iter())
        .map(
            |check| match qa::last_run(log, check).map(|run| run.end.as_ref()) {
                Some(Some(end)) => {
                    let passed = if end.exit == 0 { "passed" } else { "failed" };
                    format!("- `{check}`: exit {}, {passed}", end.exit)
                }
                Some(None) => format!("- `{check}`: its last run has no end, as one interrupted"),
                None => format!("- `{check}`: did not run in the last visit to QA"),
            },
        )
        .collect();
    let listed = if lines.is_empty() {
        "QA declared no check.".to_owned()
    } else {
        lines.join("\n")
    };
    format!("## The last run of each check in the last visit to QA\n\n{listed}")
}
