//! A whole Yard Log as `loft yard read` gives it: its root, its stages in order, each with its
//! blocks in order, an issue or a gap with what closed it, and its open submissions, listed apart
//! for each agent that sent them.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use yardlog::YardLog;
use yardlog::assembly::returns::gaps::{self, Closure};
use yardlog::log::{Block, Given, Submission, reached};
use yardlog::query::{self, State};

use super::render::{act, actor, block};
use super::render_runs::{Liveness, changed_after};
use crate::yard::caller::{Continuations, Identity};

/// What a read returns of Yard Log.
pub struct Selection {
    /// Only the blocks that reached this copy after this revision.
    pub since: Option<u64>,
    /// Every version of each block, oldest first.
    pub every_version: bool,
    /// Include terminal submissions as well as the open-submission list.
    pub submissions: bool,
}

/// Yard Log's root: its key, title, branch, base branch, a wave's or a sub-assembly's parent,
/// format, the Act that opened it, and how it closed.
pub fn root(log: &YardLog, closed_by_merge: bool) -> Value {
    let root = &log.root;
    let mut fields = Map::new();
    fields.insert("key".to_owned(), json!(root.key.to_string()));
    fields.insert("title".to_owned(), json!(root.title));
    fields.insert("branch".to_owned(), json!(root.branch));
    fields.insert("base".to_owned(), json!(root.base));
    if let Some(parent) = &root.parent {
        let mut link = json!({
            "key": parent.key.to_string(),
            "openedBy": parent.opened_by.to_string(),
        });
        if let Some(task) = parent.task {
            link["task"] = json!(task.to_string());
        }
        fields.insert("parent".to_owned(), link);
    }
    if let Some(opened_as) = &root.opened_as {
        fields.insert("openedAs".to_owned(), json!(opened_as));
    }
    fields.insert("format".to_owned(), json!(root.format.to_string()));
    fields.insert("opened".to_owned(), act(&root.opened));
    if let Some(closed) = &root.closed {
        fields.insert("closed".to_owned(), act(closed));
    }
    fields.insert(
        "closedBy".to_owned(),
        json!(closed_by(log.is_closed(), closed_by_merge)),
    );
    let merged: Vec<String> = root.merged.iter().map(ToString::to_string).collect();
    fields.insert("merged".to_owned(), json!(merged));
    if let Some(assembly) = super::render_assembly::section(log, closed_by_merge) {
        fields.insert("assembly".to_owned(), assembly);
    }
    Value::Object(fields)
}

/// How Yard Log is closed: by an agent, by the merge into the base branch, or not at all.
pub const fn closed_by(closed: bool, by_merge: bool) -> &'static str {
    match (closed, by_merge) {
        (true, _) => "agent",
        (false, true) => "merge",
        (false, false) => "open",
    }
}

/// The stages in order, each with the blocks the selection returns and every run of its checks;
/// a stage is returned where it changed after `since`, or holds a block or a run that did.
pub fn stages(log: &YardLog, selection: &Selection) -> Vec<Value> {
    let after = |reached: u64| selection.since.is_none_or(|since| reached > since);
    let liveness = Liveness::of(log);
    let mut stages = Vec::new();
    for file in &log.stages {
        let blocks: Vec<Value> = file
            .blocks
            .iter()
            .filter(|b| after(b.reached()))
            .map(|b| {
                let mut given = block(log, b, Some(&file.stage), selection.every_version);
                let closed = super::render_qa::closure(log, b).or_else(|| gap_closure(log, b));
                if let Some(closed) = closed {
                    given["closure"] = closed;
                }
                given
            })
            .collect();
        let ran = (file.runs.iter()).any(|run| {
            selection
                .since
                .is_none_or(|since| changed_after(log, run, since))
        });
        if blocks.is_empty() && !after(file.stage.reached()) && !ran {
            continue;
        }
        let mut stage = block(log, &file.stage, None, selection.every_version);
        stage["blocks"] = Value::Array(blocks);
        if !file.runs.is_empty() {
            stage["runs"] = super::render_runs::of(log, &file.runs, &liveness);
        }
        stages.push(stage);
    }
    stages
}

/// What closed the gap the question `block` raises, where it reads as closed (the Feature "Raise a
/// spec gap in the main"): the return the person's answer started, which names it, with who made
/// the return and when; or the person's answer that set it aside, with who gave it, when, and
/// their own words where they gave any.
fn gap_closure(log: &YardLog, block: &Block) -> Option<Value> {
    Some(match gaps::closure(log, block)? {
        Closure::Returned(back) => json!({
            "by": "return",
            "return": back.key.to_string(),
            "act": act(&back.deed.act),
        }),
        Closure::SetAside(response) => {
            let mut closed = json!({ "by": "set-aside", "act": act(&response.act) });
            if let Given::Answer {
                words: Some(words), ..
            } = &response.given
                && !words.trim().is_empty()
            {
                closed["words"] = json!(words);
            }
            closed
        }
    })
}

/// The open submissions, listed apart for each agent they count as sent by.
pub fn submissions(log: &YardLog, continuations: &Continuations) -> Vec<Value> {
    let mut by_agent: BTreeMap<Option<Identity>, (Value, Vec<Value>)> = BTreeMap::new();
    for submission in &log.root.submissions {
        if query::state_of(log, submission) != State::Open {
            continue;
        }
        let sender = query::sender(submission);
        let entry = by_agent
            .entry(continuations.identity_of(sender))
            .or_insert_with(|| (actor(sender), Vec::new()));
        let blocks: Vec<String> = submission.blocks.iter().map(ToString::to_string).collect();
        entry.1.push(json!({
            "key": submission.key.to_string(),
            "state": State::Open.as_str(),
            "blocks": blocks,
            "sent": act(query::sending(submission)),
            "sentReached": sent_reached(submission),
        }));
    }
    by_agent
        .into_values()
        .map(|(agent, open)| json!({ "agent": agent, "open": open }))
        .collect()
}

/// The arrival of the send currently counted, independent of subsequent lifecycle changes.
pub fn sent_reached(submission: &Submission) -> u64 {
    let sent = query::sending(submission);
    let change = submission
        .changes
        .iter()
        .find(|change| &change.act == sent)
        .expect("a submission holds its sending Act");
    reached(sent, change.arrived)
}

/// Submission history, including terminal states and the local revision of arrival.
pub fn sent(log: &YardLog) -> Value {
    Value::Array(
        log.root
            .submissions
            .iter()
            .map(|submission| {
                let changes: Vec<Value> = submission
                    .changes
                    .iter()
                    .map(|change| json!({ "what": change.what.as_str(), "act": act(&change.act) }))
                    .collect();
                json!({
                    "key": submission.key.to_string(),
                    "agent": actor(query::sender(submission)),
                    "blocks": submission.blocks.iter().map(ToString::to_string).collect::<Vec<_>>(),
                    "state": query::state_of(log, submission).as_str(),
                    "reached": submission.reached(),
                    "changes": changes,
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests;
