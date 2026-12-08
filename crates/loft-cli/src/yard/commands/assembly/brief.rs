//! `loft yard assembly brief` (the Feature "Start each station from its inputs"): the brief of the
//! station the branch's Assembly stands at, for the cycle it is in. It gives what the station
//! takes from the stations before it, and nothing else of them: Order the Assembly's name,
//! Specify the intent as the person agreed it, Build the spec diff they approved, QA that spec
//! diff with the tasks Build did and the checks declared, and Ship QA's proof with the last run
//! of each of its checks. A cycle a return started adds the person's prompt for the stage. A
//! host's adapter starts the station's conversation from it, and learns from `workedEarlier`
//! whether the asking session's conversation may still hold earlier stations' work. A plain Yard Log, a branch with
//! none and a shipped or dropped Assembly give no brief, with the outcome `none`. It reads Yard
//! Log and writes nothing.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::assembly::standing::{State, standing};
use yardlog::assembly::{gates, qa};
use yardlog::log::{Block, Version};
use yardlog::record::assembly::{Assembly, Cycle, Ending, Return};
use yardlog::record::body::{Body, Issue, Question, TaskState};
use yardlog::record::line::{BUILD, ORDER, QA, SHIP, SPECIFY, Station};
use yardlog::{Actor, Agent, YardLog};
use yardlog_store::Held;

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Runner};
use crate::yard::branch::{Branch, log_of};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::page::{render, render_qa, render_spec_diff};
use crate::yard::working_tree::{Follows, target};

pub const SCHEMA: &str = "loft-yard-assembly-brief/1";
const BRIEFED: &str = "briefed";
const NONE: &str = "none";
const PLAIN: &str = "The branch's Yard Log is a plain one, so no brief";

#[derive(Args)]
pub struct BriefArgs {
    #[command(flatten)]
    pub agent: Runner,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: BriefArgs) -> Finished {
    let as_json = args.output.json();
    failure::end(SCHEMA, as_json, attempt(root, args), |outcome, fields| {
        let said = if outcome == BRIEFED { "text" } else { "note" };
        fields[said].as_str().unwrap_or_default().to_owned()
    })
}

/// The brief of the Assembly on the branch the agent's working tree, or `dir`, is on.
fn attempt(dir: &Path, args: BriefArgs) -> Result<(&'static str, Value), Failure> {
    let caller = Caller::new(&args.agent);
    let dir = target(
        dir,
        args.agent.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(&dir, args.beyond)?;
    let mut fields = branch.located();
    if let Some(object) = fields.as_object_mut() {
        object.remove("commonDir");
    }
    let held = branch.store.read()?;
    // A plain Yard Log, as nearly every turn's end meets, is told apart before git is asked.
    if log_of(&held).is_some_and(|log| log.assembly().is_none()) {
        return Ok(none(fields, PLAIN));
    }
    let on_base = branch.merged(&held)?;
    let log = match held {
        Held::Log(log) => *log,
        // Yard Log of a newer format is briefed from what this `loft` can read of it.
        Held::Newer(_) => match branch.store.read_partial()? {
            Some(partial) => partial.log,
            None => return Ok(none(fields, "The branch has no Yard Log, so no brief")),
        },
        Held::Absent => return Ok(none(fields, "The branch has no Yard Log, so no brief")),
    };
    let Some(standing) = standing(&log, on_base) else {
        return Ok(none(fields, PLAIN));
    };
    let (Some(cycle), State::AtWork | State::WaitsOnYou | State::Paused) =
        (standing.cycle, standing.state)
    else {
        let said = format!("The Assembly is {}, so no brief", standing.state.as_str());
        return Ok(none(fields, &said));
    };
    let assembly = standing.assembly;
    let Some((_, station)) = assembly.line.station(&cycle.station) else {
        return Ok(none(
            fields,
            "The Assembly stands at no station of its line",
        ));
    };
    briefed(&log, assembly, (cycle, station), &mut fields);
    fields["workedEarlier"] = json!(worked_earlier(&log, cycle, caller.agent.as_ref()));
    Ok((BRIEFED, fields))
}

/// Whether `agent`'s session recorded anything in `log` before `cycle` started: work at an
/// earlier station that its conversation may still hold, as when the whole of Order ran in the
/// session's first turn. Any agent of the session counts, its subagents too.
fn worked_earlier(log: &YardLog, cycle: &Cycle, agent: Option<&Agent>) -> bool {
    let Some(asking) = agent else { return false };
    log.root.acts.iter().any(|act| {
        act.revision < cycle.act.revision
            && matches!(&act.actor, Actor::Agent(by)
                if by.host == asking.host && by.session == asking.session)
    })
}

/// `fields` with the outcome `none` and the `note` that says why.
fn none(mut fields: Value, note: &str) -> (&'static str, Value) {
    fields["note"] = json!(note);
    (NONE, fields)
}

/// Puts into `fields` the brief of `station`, where the Assembly whose Yard Log is `log` is in
/// `cycle`.
fn briefed(
    log: &YardLog,
    assembly: &Assembly,
    (cycle, station): (&Cycle, &Station),
    fields: &mut Value,
) {
    let number = number_of(assembly, cycle);
    fields["assembly"] = json!({
        "key": log.root.key.to_string(),
        "short": log.root.key.short(),
        "name": assembly.name,
    });
    fields["station"] = json!({ "id": station.id.as_str(), "title": station.title });
    fields["cycle"] = json!({ "key": cycle.key.to_string(), "number": number });
    let back = started_by(assembly, cycle);
    let mut text = vec![
        format!(
            "# {}, cycle {number}, of the Assembly {} ({})",
            station.title,
            assembly.name,
            log.root.key.short()
        ),
        format!(
            "You start {} from this brief: what it takes from the stations before it. Yard Log \
             keeps the rest. Read Yard Log for your working stage before you work, and read \
             earlier stations there only where your work needs them.",
            station.title
        ),
    ];
    if let Some(back) = back {
        let from = title_of(assembly, back);
        fields["returned"] = json!({
            "key": back.key.to_string(),
            "from": { "id": back.from.as_str(), "title": from },
            "reason": back.reason,
        });
        text.push(format!(
            "## Sent back from {from}\n\nThe person sent the Assembly back to {}. Their prompt \
             for the stage:\n\n{}",
            station.title,
            quoted(&back.reason)
        ));
        if let Some((issues, listed)) = carried(log, back) {
            fields["returned"]["issues"] = issues;
            text.push(listed);
        }
    }
    text.extend(inputs(log, assembly, station));
    fields["text"] = json!(text.join("\n\n"));
}

/// The sections of the inputs `station` takes from the stations before it.
fn inputs(log: &YardLog, assembly: &Assembly, station: &Station) -> Vec<String> {
    match station.id.as_str() {
        ORDER => vec![format!("## The request\n\n{}", assembly.name)],
        SPECIFY => vec![intent(log)],
        BUILD => vec![spec_diff(log)],
        QA => vec![spec_diff(log), done_tasks(log), declared(log)],
        SHIP => vec![proof(log), last_runs(log)],
        _ => Vec::new(),
    }
}

/// The number of `cycle` among its station's cycles, from 1, in the order they started.
fn number_of(assembly: &Assembly, cycle: &Cycle) -> usize {
    (assembly.cycles_in_order().into_iter())
        .filter(|each| each.station == cycle.station)
        .position(|each| each.key == cycle.key)
        .unwrap_or(0)
        + 1
}

/// The return that started `cycle`: the one the cycle before it ended with, where it sent the
/// Assembly back to `cycle`'s station.
fn started_by<'a>(assembly: &'a Assembly, cycle: &Cycle) -> Option<&'a Return> {
    let cycles = assembly.cycles_in_order();
    let at = cycles.iter().position(|each| each.key == cycle.key)?;
    let before = cycles.get(at.checked_sub(1)?)?;
    let Some(Ending::Returned(key)) = before.end.as_ref().map(|end| &end.how) else {
        return None;
    };
    (assembly.returns.iter()).find(|back| back.key == *key && back.to == cycle.station)
}

/// The issues `back` carries, each by its id, its prompt and what it stands on, and the section of
/// the brief that lists them, where it carries any.
fn carried(log: &YardLog, back: &Return) -> Option<(Value, String)> {
    let issues: Vec<(&Block, &Question, &Issue)> = (back.issues.iter())
        .filter_map(|key| {
            let (_, block) = log.block(*key)?;
            let Body::Question(question) = &block.current().body else {
                return None;
            };
            Some((block, question, question.issue.as_ref()?))
        })
        .collect();
    if issues.is_empty() {
        return None;
    }
    let listed = (issues.iter())
        .map(|(block, question, issue)| {
            json!({
                "key": block.key.to_string(),
                "id": block.id.to_string(),
                "prompt": question.prompt,
                "standsOn": render::issue(issue),
            })
        })
        .collect();
    let lines: Vec<String> = (issues.iter())
        .map(|(block, question, issue)| {
            let header = &question.header;
            format!("- `{}`, {header}: {}", block.id, stands_on(issue))
        })
        .collect();
    let text = format!(
        "### The issues it carries\n\nEach issue by its id, with what it stands on. Close a \
         review's finding with a task that names its id in `closes`.\n\n{}",
        lines.join("\n")
    );
    Some((Value::Array(listed), text))
}

/// What the issue `issue` stands on, in words.
fn stands_on(issue: &Issue) -> String {
    match issue {
        Issue::Run(run) => format!("the failed run `{run}`"),
        Issue::Finding {
            rule,
            node: Some(node),
            ..
        } => format!("the finding {rule} on `{node}`"),
        Issue::Finding { rule, .. } => format!("the finding {rule}"),
        Issue::Review(words) => format!("the review's finding: {words}"),
    }
}

/// The title of the station `back` came from.
fn title_of(assembly: &Assembly, back: &Return) -> String {
    assembly.line.station(&back.from).map_or_else(
        || back.from.as_str().to_owned(),
        |(_, station)| station.title.clone(),
    )
}

/// `text` as a Markdown quotation.
fn quoted(text: &str) -> String {
    text.lines()
        .map(|line| format!("> {line}").trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The title and Markdown of the version of an approval the person approved.
fn approved_text(approved: Option<(&Block, &Version)>) -> Option<String> {
    approved.and_then(|(_, version)| match &version.body {
        Body::Approval(approval) => {
            Some(format!("### {}\n\n{}", approval.title, approval.markdown))
        }
        _ => None,
    })
}

/// The intent as the person agreed it.
fn intent(log: &YardLog) -> String {
    let agreed = approved_text(gates::intent(log));
    format!(
        "## The intent the person agreed\n\n{}",
        agreed
            .unwrap_or_else(|| "No intent was agreed: read Order's stage in Yard Log.".to_owned())
    )
}

/// The spec diff the person approved, as it was pinned, with each node and decision it adds,
/// changes or removes.
fn spec_diff(log: &YardLog) -> String {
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
    let mut entries = Vec::new();
    for list in ["added", "changed", "removed"] {
        for entry in nodes[list].as_array().into_iter().flatten() {
            entries.push(node_line(list, entry));
        }
    }
    if entries.is_empty() {
        entries.push(match approved_text(gates::spec_approval(log)) {
            Some(text) => format!(
                "It changes nothing: the work builds on the specification as it stands, as the \
                 approval the person approved says.\n\n{text}"
            ),
            None => "It changes nothing.".to_owned(),
        });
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

/// QA's proof: each criterion of its last `trace` view and whether it passes.
fn proof(log: &YardLog) -> String {
    let proof = render_qa::of(log).map_or(Value::Null, |qa| qa["proof"].clone());
    let listed = match proof["criteria"].as_array() {
        Some(criteria) if !criteria.is_empty() => (criteria.iter())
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
                format!(
                    "- criterion{label} `{}`: {}: {passes}",
                    criterion["key"].as_str().unwrap_or_default(),
                    criterion["name"].as_str().unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => proof["note"]
            .as_str()
            .unwrap_or("QA recorded no proof.")
            .to_owned(),
    };
    format!("## QA's proof\n\n{listed}")
}

/// The last run at QA of each check declared there, with its exit code.
fn last_runs(log: &YardLog) -> String {
    let lines: Vec<String> = (qa::declared(log).into_iter())
        .map(
            |check| match qa::last_run(log, check).map(|run| run.end.as_ref()) {
                Some(Some(end)) => {
                    let passed = if end.exit == 0 { "passed" } else { "failed" };
                    format!("- `{check}`: exit {}, {passed}", end.exit)
                }
                Some(None) => format!("- `{check}`: its last run has no end, as one interrupted"),
                None => format!("- `{check}`: never ran at QA"),
            },
        )
        .collect();
    let listed = if lines.is_empty() {
        "QA declared no check.".to_owned()
    } else {
        lines.join("\n")
    };
    format!("## The last run of each check at QA\n\n{listed}")
}
