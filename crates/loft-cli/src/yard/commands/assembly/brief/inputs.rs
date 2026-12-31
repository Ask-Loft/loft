//! The sections of a station's brief that give what it takes from the stations before it: Intent
//! the Assembly's name, Specify the intent as the person agreed it, Build the spec diff they
//! approved, QA that spec diff with the tasks Build did and the checks declared, and Ship QA's
//! proof with the last run of each of its checks and the delivery steps left to take.

use std::path::Path;

use serde_json::Value;
use yardlog::YardLog;
use yardlog::assembly::{gates, qa};
use yardlog::log::{Block, Version};
use yardlog::record::assembly::Assembly;
use yardlog::record::body::{Approval, Body, TaskState};
use yardlog::record::line::{BUILD, ORDER, QA, SHIP, SPECIFY, Station};

use super::points;
use crate::yard::page::{render_qa, render_spec_diff};

/// The sections of the inputs `station` takes from the stations before it, for the Assembly in
/// the directory `tree`.
pub(super) fn of(
    log: &YardLog,
    assembly: &Assembly,
    station: &Station,
    tree: &Path,
) -> Vec<String> {
    match station.id.as_str() {
        ORDER => vec![format!("## The request\n\n{}", assembly.name)],
        SPECIFY => vec![intent(log)],
        BUILD => vec![spec_diff(log, tree)],
        QA => vec![spec_diff(log, tree), done_tasks(log), declared(log)],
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

/// The intent as the person agreed it.
fn intent(log: &YardLog) -> String {
    let agreed = approval(gates::intent(log)).map(points::intent);
    format!(
        "## The intent the person agreed\n\n{}",
        agreed
            .unwrap_or_else(|| "No intent was agreed: read Intent's stage in Yard Log.".to_owned())
    )
}

/// The spec diff the person approved, as it was pinned, with each file, node and decision it adds,
/// changes or removes, how to read the change of each file, and its answer to the intent where it
/// changes no node or decision.
fn spec_diff(log: &YardLog, tree: &Path) -> String {
    let (Some(diff), Some(nodes)) = (render_spec_diff::of(log), render_spec_diff::nodes(log))
    else {
        return "## The spec diff the person approved\n\nNo `spec-change` view was recorded at \
                Specify, so there is no spec diff: read Specify's stage in Yard Log."
            .to_owned();
    };
    let at = |name: &str| diff[name].as_str().map(|text| format!("`{text}`"));
    let pinned = if diff["pinned"] == true {
        "Pinned when spec approved passed"
    } else {
        "Not pinned yet: the latest view at Specify"
    };
    let mut lines = vec![
        "## The spec diff the person approved".to_owned(),
        format!(
            "{pinned}, at the state root {} and the commit {}.",
            at("stateRoot").unwrap_or_else(|| "unrecorded".to_owned()),
            at("commit").unwrap_or_else(|| "unrecorded".to_owned())
        ),
    ];
    let base = render_spec_diff::base_commit(log);
    lines.extend(changed_files(&diff, base.as_deref()));
    let mut entries = Vec::new();
    for list in ["added", "changed", "removed"] {
        for entry in nodes[list].as_array().into_iter().flatten() {
            entries.push(node_line(list, entry));
        }
    }
    if entries.is_empty() {
        entries.push(builds_on(log, tree, diff["unchanged"] == true));
    } else {
        entries.push(
            "`loft find <key>` names where each is written, and `loft status` compares the tree \
             with the base revision."
                .to_owned(),
        );
    }
    lines.push(entries.join("\n"));
    lines.join("\n\n")
}

/// That the spec diff changes nothing, where it is `unchanged`, or else no node, with the answer
/// the person approved, which names what the work builds on.
fn builds_on(log: &YardLog, tree: &Path, unchanged: bool) -> String {
    let (what, stands) = if unchanged {
        ("nothing", "as it stands")
    } else {
        ("no node", "as this change leaves it")
    };
    let approved = approval(gates::spec_approval(log));
    match approved.map(|held| points::answer(log, tree, held)) {
        Some(text) => format!(
            "It changes {what}: the work builds on the specification {stands}, as the approval \
             the person approved says.\n\n{text}"
        ),
        None => format!("It changes {what}."),
    }
}

/// The files beside the document that the spec diff `diff` adds, changes or removes, each by how
/// it changed and its path, with how to read its change since the commit `base`. One that it adds
/// is read whole, as `git diff` shows nothing of a file that git does not track yet; for the others
/// it says where to run the command, as git reads the path from the current directory. None where
/// the spec diff gives no file.
fn changed_files(diff: &Value, base: Option<&str>) -> Option<String> {
    let files = diff["files"].as_array().filter(|files| !files.is_empty())?;
    let line = |file: &Value| {
        let change = file["change"].as_str().unwrap_or_default();
        let path = file["path"].as_str().unwrap_or_default();
        let read = match base {
            Some(base) if change != "added" => {
                format!("`git diff {base} -- {path}` shows its change")
            }
            _ => "read the whole file".to_owned(),
        };
        format!("- {change} file `{path}`: {read}")
    };
    let mut parts = vec![files.iter().map(line).collect::<Vec<_>>().join("\n")];
    if base.is_some() && files.iter().any(|file| file["change"] != "added") {
        parts.push(
            "Run `git diff` in the directory of the Assembly's worktree that holds `spec/`: \
             elsewhere it prints nothing, and does not fail."
                .to_owned(),
        );
    }
    Some(parts.join("\n\n"))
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
