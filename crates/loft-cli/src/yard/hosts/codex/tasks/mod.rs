//! Successful native plan updates become tasks of the agent's working stage, with stable
//! text-and-occurrence identities, applied to Yard Log as it stands under its lock.

pub mod task_bindings;
pub mod task_writes;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use yardlog::input::Input;
use yardlog::log::{Block, StageFile};
use yardlog::record::body::{Body, Task, TaskState, TaskType};
use yardlog::write::Facts;
use yardlog::write::task_change::{change_tasks, input};
use yardlog::{Agent, Handle, YardLog, query, stages};

use super::Result;
use super::commands::{self, Caller};
use super::hook::{Hook, HookKind};
use task_bindings::Reference;
use task_writes::wrote;

fn successful(response: &Value) -> bool {
    response
        .as_str()
        .is_some_and(|text| text.trim() == "Plan updated")
        || response["success"] == true
        || (response["isError"] == false && response["content"].is_array())
}

fn steps(hook: &Hook) -> Option<Vec<(&str, TaskState)>> {
    if hook.kind() != HookKind::PostToolUse
        || hook.0["tool_name"] != "update_plan"
        || !successful(&hook.0["tool_response"])
    {
        return None;
    }
    let steps: Vec<_> = hook.0["tool_input"]["plan"]
        .as_array()?
        .iter()
        .map(|step| {
            let text = step["step"]
                .as_str()
                .filter(|text| !text.trim().is_empty())?;
            let status = match step["status"].as_str()? {
                "pending" => TaskState::Open,
                "in_progress" => TaskState::Active,
                "completed" => TaskState::Done,
                _ => return None,
            };
            Some((text, status))
        })
        .collect::<Option<_>>()?;
    let mut seen = BTreeSet::new();
    for (text, _) in &steps {
        match task_bindings::reference(text) {
            Reference::Invalid => return None,
            Reference::Bound(id) if !seen.insert(id) => return None,
            _ => {}
        }
    }
    Some(steps)
}

fn digest(value: &Value) -> String {
    let mut hex = crate::yard::session::digest::json_hex(value);
    hex.truncate(24);
    hex
}

/// The task block of `block`, where it is one.
fn task_of(block: &Block) -> Option<&Task> {
    match &block.current().body {
        Body::Task(task) => Some(task),
        _ => None,
    }
}

/// The changes a plan makes: its bound steps' tasks, and its plain steps mirrored into the
/// agent's working stage, each task new or changed as it stands; a task the plan no longer
/// holds that the agent may still change is dropped. A task new in a stage the agent does not
/// own is assigned to it.
fn batch(log: &YardLog, caller: &Caller, steps: &[(&str, TaskState)]) -> Vec<Input> {
    let agent = caller.agent();
    let mut batch = task_bindings::batch(log, &agent, steps);
    let Some(file) = stages::working_stage(log, &agent, None)
        .and_then(|key| log.stages.iter().find(|file| file.stage.key.stage() == key))
    else {
        return batch;
    };
    let prefix = format!(
        "codex-task-{}-",
        digest(&json!([
            caller.session,
            caller.agent,
            file.stage.key.to_string()
        ]))
    );
    let existing: BTreeMap<&str, (&Handle, &Task)> = file
        .blocks
        .iter()
        .filter(|block| block.id.as_str().starts_with(&prefix))
        .filter_map(|block| Some((block.id.as_str(), (&block.id, task_of(block)?))))
        .collect();
    let mut seen: BTreeSet<String> = steps
        .iter()
        .filter_map(|(text, _)| match task_bindings::reference(text) {
            Reference::Bound(id) => Some(id.to_owned()),
            _ => None,
        })
        .collect();
    let mut occurrences = BTreeMap::new();
    for (text, state) in steps {
        if task_bindings::reference(text) != Reference::Plain {
            continue;
        }
        let occurrence = occurrences.entry(*text).or_insert(0usize);
        let id = format!("{prefix}{}", digest(&json!([text, occurrence])));
        *occurrence += 1;
        if !seen.insert(id.clone()) {
            continue;
        }
        let change = match existing.get(id.as_str()) {
            Some((handle, _)) => task_bindings::mirror(log, &agent, handle, *state),
            None => created(log, file, &agent, &id, text, *state),
        };
        batch.extend(change);
    }
    for (id, (handle, _)) in existing {
        if !seen.contains(id) {
            batch.extend(task_bindings::mirror(
                log,
                &agent,
                handle,
                TaskState::Dropped,
            ));
        }
    }
    batch
}

/// The task a new plain step makes, assigned to the agent where it does not own the stage.
fn created(
    log: &YardLog,
    file: &StageFile,
    agent: &Agent,
    id: &str,
    text: &str,
    state: TaskState,
) -> Option<Input> {
    let owns = query::owner(&file.stage).is_some_and(|owner| log.lineage.same(owner, agent));
    let task = Task {
        title: text.to_owned(),
        detail: None,
        state,
        reason: None,
        kind: TaskType::Regular,
        assignee: (!owns).then(|| agent.clone()),
        serves: Vec::new(),
        closes: None,
        commit: None,
        sub_assembly: None,
    };
    Some(input(&Handle::parse(id).ok()?, &file.stage.id, task))
}

/// Mirrors a successful plan update.
pub fn mirror(hook: &Hook, caller: &Caller, port: u16) -> Result<()> {
    let Some(steps) = steps(hook) else {
        return Ok(());
    };
    commands::change_tasks(hook.dir(), caller, port, |log, context, facts| {
        let facts = Facts {
            mirrored: true,
            ..facts.clone()
        };
        let change = change_tasks(log, batch(log, caller, &steps), context, &facts)?;
        Ok((wrote(&change), ()))
    })
    .map(|_| ())
}
