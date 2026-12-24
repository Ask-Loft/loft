//! The points of the agreed intent in a station's brief, by their numbers: as Specify takes them,
//! each with its reason, and as Build and QA take a spec diff that changes nothing, each with the
//! spec nodes that meet it.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;
use yardlog::YardLog;
use yardlog::assembly::answered::{self, Point, points};
use yardlog::record::answer::Answer;
use yardlog::record::body::Approval;
use yardlog::record::intent::{Intent, Reasoned};

use crate::yard::page::render_spec_diff;

/// The intent `approval` holds: its title and words, its points and what it leaves out.
pub(super) fn intent(approval: &Approval) -> String {
    let mut parts = vec![words(approval)];
    parts.extend(listed(&approval.intent));
    parts.join("\n\n")
}

/// The answer `approval`, the spec diff's in `log`, gives each point of the intent, its nodes
/// named as the specification under `tree` names them; its words where it holds no answer.
pub(super) fn answer(log: &YardLog, tree: &Path, approval: &Approval) -> String {
    let Some(intent) = answered::asked(log).filter(|_| approval.answer != Answer::default()) else {
        return words(approval);
    };
    let keys: BTreeSet<_> = answered::named(&approval.answer).collect();
    let nodes = render_spec_diff::named(log, tree, &keys);
    let met = |point: Point<'_>| {
        let met = (approval.answer.answers.iter()).find(|met| met.to == point.number);
        let mut lines = vec![numbered(point)];
        for key in met.iter().flat_map(|met| &met.met_by) {
            let key = key.to_string();
            let node = (nodes
                .as_ref()
                .and_then(Value::as_array)
                .into_iter()
                .flatten())
            .find(|node| node["key"] == key);
            lines.push(node.map_or_else(|| format!("   - `{key}`"), |node| named(&key, node)));
        }
        lines.extend(
            met.and_then(|met| met.because.as_ref())
                .map(|why| format!("   {why}")),
        );
        lines.join("\n")
    };
    let mut parts = vec![format!("### {}", approval.title)];
    parts.push(points(intent).map(met).collect::<Vec<_>>().join("\n"));
    parts.extend(reasoned("Left open on purpose:", &approval.answer.open));
    parts.join("\n\n")
}

/// The line of a node that meets a point.
fn named(key: &str, node: &Value) -> String {
    let label = (node["label"].as_str())
        .map(|label| format!(" {label}"))
        .unwrap_or_default();
    format!(
        "   - {}{label} `{key}`: {}",
        node["kind"].as_str().unwrap_or("node"),
        node["name"].as_str().unwrap_or_default()
    )
}

fn words(approval: &Approval) -> String {
    format!("### {}\n\n{}", approval.title, approval.markdown)
}

fn numbered(point: Point<'_>) -> String {
    format!("{}. {}", point.number, point.words)
}

/// The lists of `intent`: its aims and what it keeps by their numbers, and what it leaves out.
fn listed(intent: &Intent) -> Vec<String> {
    let list = |head: &str, is_aim: bool| {
        let lines: Vec<String> = points(intent)
            .filter(|point| point.is_aim == is_aim)
            .map(|point| {
                let why = point.because.map(|why| format!("\n   Because: {why}"));
                numbered(point) + &why.unwrap_or_default()
            })
            .collect();
        (!lines.is_empty()).then(|| format!("{head}\n\n{}", lines.join("\n")))
    };
    [
        list("The aims:", true),
        list("What stays:", false),
        reasoned("Left out:", &intent.leaves_out),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The list of `things` under `head`, each with its reason, where there is any.
fn reasoned(head: &str, things: &[Reasoned]) -> Option<String> {
    let lines: Vec<String> = (things.iter())
        .map(|thing| match &thing.because {
            Some(why) => format!("- {}\n  Because: {why}", thing.what),
            None => format!("- {}", thing.what),
        })
        .collect();
    (!lines.is_empty()).then(|| format!("{head}\n\n{}", lines.join("\n")))
}
