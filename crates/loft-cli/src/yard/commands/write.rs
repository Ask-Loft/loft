//! `loft yard write` (the Write blocks Feature): a batch of blocks, written whole or not at all.
//! An agent's first write on a branch opens its Yard Log; a batch marked with `--send` opens a
//! submission of its questions, approvals and plans. Yard Log in an older format is written in
//! this `loft`'s format with the batch, as one write.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::input::{Fault, Input, Request, read_batch};
use yardlog::log::Parent;
use yardlog::record::body::Status;
use yardlog::write::{Context, Refusal, Reports, Written};
use yardlog::{Agent, Format, Time, YardLog, query};
use yardlog_store::Held;

use crate::finish::Finished;
use crate::yard::args::{DEFAULT_BASE, ParentArg, WriteArgs};
use crate::yard::branch::{Branch, Unapplied, log_of, revision_of};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::page::render;
use crate::yard::page::views::Views;
use crate::yard::working_tree::{Follows, target, wrote};

const SCHEMA: &str = "loft-yard-write/3";
const OUTCOME: &str = "written";

pub fn run(root: &Path, args: WriteArgs) -> Finished {
    let as_json = args.output.json();
    let written = attempt(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, written, |_, fields| {
        let mut text = format!(
            "Yard Log of {} at revision {}; {}",
            fields["branch"].as_str().unwrap_or_default(),
            fields["revision"],
            super::read::page_line(&fields["page"])
        );
        for warning in fields["warnings"].as_array().into_iter().flatten() {
            text.push_str("\nwarning: ");
            text.push_str(warning.as_str().unwrap_or_default());
        }
        text
    })
}

/// What a write applied: the batch's result, the format Yard Log was upgraded from, and the
/// kinds of the events of the writer's mode it makes, at the time it was applied.
struct Applied {
    written: Written,
    upgraded_from: Option<Format>,
    moves: Vec<&'static str>,
    at: Time,
}

fn attempt(dir: &Path, args: WriteArgs) -> Result<Value, Failure> {
    let caller = Caller::new(&args.writer.clone().into());
    let dir = &target(
        dir,
        args.writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(dir, args.beyond)?;
    let batch = crate::yard::input::json(&args.input)?;
    let at = crate::yard::now()?;
    let agent = caller.agent().clone();
    let held = branch.open(at, || Ok(yardlog::Actor::Agent(agent.clone())))?;
    let inputs = match read_batch(&batch) {
        Ok(inputs) => inputs,
        Err(faults) => return Err(branch.refused(&held, faults.iter().map(fault).collect())),
    };
    branch.refuse_if_merged(&held)?;
    let screened = parent::screen(&branch, &held, args.parent.as_ref(), &inputs)?;
    let judged = guard::screen(&branch, &held, &agent, (&inputs, args.send), at)?;
    let context = Context {
        at,
        agent: agent.clone(),
        base: args.based_on,
        send: args.send,
    };
    let branch_name = branch.store.branch().to_owned();
    // The views compare with the base branch Yard Log records, or the one this write opens it on.
    let base = match log_of(&held) {
        Some(log) => log.root.base.clone(),
        None => opening_base(
            &branch,
            dir,
            args.base.as_deref(),
            args.parent.as_ref(),
            args.default_base.as_deref(),
        )?,
    };
    let views = Views {
        tree: dir,
        base: &base,
        at,
    };
    // The views read the specification and git, and need nothing of Yard Log: each is computed
    // before Yard Log's lock is taken, so that no other command waits on them.
    let reports: Reports = inputs
        .iter()
        .filter_map(|input| match &input.request {
            Request::Loft(request) => Some((input.id.clone(), views.report(request))),
            _ => None,
        })
        .collect();
    let applied = branch.update(|current| {
        screened
            .under_lock(&branch, &inputs, current.as_ref())
            .map_err(Unapplied::Failed)?;
        apply(
            current,
            (&branch_name, &base, screened.parent()),
            &inputs,
            context,
            &reports,
            crate::yard::now,
        )
    })?;
    match applied {
        Ok(applied) => {
            wrote(&agent, branch.tree(), at);
            guard::post(&judged, &agent, branch.tree(), at);
            post_moves(&agent, &branch, &applied);
            let mut written = result(&branch, &applied);
            let warnings = guard::warnings(&judged);
            if !warnings.is_empty() {
                written["warnings"] = json!(warnings);
            }
            Ok(written)
        }
        Err(refusal) => Err(refusal_of(&branch, &branch.store.read()?, &refusal)),
    }
}

/// Posts the events of its writer's mode that a written batch makes (the Feature "Keep each
/// agent's mode"): a plan sent and a stage made `active`.
fn post_moves(agent: &Agent, branch: &Branch, applied: &Applied) {
    let tree = branch.tree().display().to_string();
    let events: Vec<Value> = applied
        .moves
        .iter()
        .map(|kind| {
            let mut event =
                crate::yard::session::event::agent_event(agent, &tree, kind, applied.at);
            event["via"] = "write".into();
            event
        })
        .collect();
    if !events.is_empty() {
        crate::yard::page::post::to_running(&Value::Array(events));
    }
}

/// Applies a prepared batch under the branch lock, reading its time at application.
fn apply(
    current: Option<YardLog>,
    location: (&str, &str, Option<Parent>),
    inputs: &[Input],
    mut context: Context,
    reports: &Reports,
    now: impl FnOnce() -> Result<Time, Failure>,
) -> Result<(YardLog, Applied), Unapplied<Refusal>> {
    context.at = now().map_err(Unapplied::Failed)?;
    let (branch, base, parent) = location;
    let activates = activates(current.as_ref(), inputs);
    let mut log = current.unwrap_or_else(|| {
        let mut opened = YardLog::open(branch, base, context.at, context.agent.clone());
        opened.root.parent = parent;
        opened
    });
    let upgraded_from = yardlog::write::upgrade_format(&mut log);
    let written =
        yardlog::write::write(&mut log, inputs, &context, reports).map_err(Unapplied::Refused)?;
    let sends_plan = written.submission.is_some()
        && inputs
            .iter()
            .any(|input| matches!(input.request, Request::Plan(_)));
    let moves = [(sends_plan, "plan.sent"), (activates, "stage.active")]
        .into_iter()
        .filter_map(|(moves, kind)| moves.then_some(kind))
        .collect();
    Ok((
        log,
        Applied {
            written,
            upgraded_from,
            moves,
            at: context.at,
        },
    ))
}

/// Whether `inputs` make a stage `active` that `current` does not hold as `active` (the Feature
/// "Keep each agent's mode"): writing again a stage already active moves its writer nowhere.
fn activates(current: Option<&YardLog>, inputs: &[Input]) -> bool {
    inputs.iter().any(|input| {
        let Request::Stage(stage) = &input.request else {
            return false;
        };
        let was_active = current
            .and_then(|log| log.find(&input.id))
            .is_some_and(query::is_active);
        stage.status == Status::Active && !was_active
    })
}

/// The base branch a write records as it opens Yard Log: the one `--base` names, or the parent's
/// that `--parent` names; else the local branch git says this one was cut from; else the one
/// `--default-base` names; else `develop`.
fn opening_base(
    branch: &Branch,
    dir: &Path,
    base: Option<&str>,
    parent: Option<&ParentArg>,
    default: Option<&str>,
) -> Result<String, Failure> {
    // A wave's base branch is its parent's, however its branch was cut.
    let named = base.or(parent.map(|named| named.branch.as_str()));
    if let Some(named) = named {
        return Ok(named.to_owned());
    }
    let cut_from = branch.git.cut_from(dir, branch.store.branch())?;
    Ok(cut_from.unwrap_or_else(|| default.unwrap_or(DEFAULT_BASE).to_owned()))
}

fn result(branch: &Branch, applied: &Applied) -> Value {
    let written = &applied.written;
    let mut fields = branch.fields(written.revision);
    let blocks: Vec<Value> = written
        .blocks
        .iter()
        .map(|(id, key)| json!({ "id": id.as_str(), "key": key.to_string() }))
        .collect();
    fields["blocks"] = Value::Array(blocks);
    if let Some(submission) = written.submission {
        fields["submission"] = json!(submission.to_string());
    }
    if let Some(from) = applied.upgraded_from {
        fields["upgradedFrom"] = json!(from.to_string());
    }
    fields
}

fn fault(fault: &Fault) -> Value {
    let message = if fault.field.is_empty() {
        format!("block `{}`: {}", fault.block, fault.message)
    } else {
        format!(
            "block `{}`, field `{}`: {}",
            fault.block, fault.field, fault.message
        )
    };
    failure::error("block", &message)
}

/// The result of a refused batch: each fault, and for a stale batch each block changed since
/// its base revision, with its current version.
pub(super) fn refusal_of(branch: &Branch, held: &Held, refusal: &Refusal) -> Failure {
    let message = refusal.to_string();
    let errors = match refusal {
        Refusal::Faults(faults) => faults.iter().map(fault).collect(),
        Refusal::Closed => vec![failure::error("closed", &message)],
        Refusal::Newer(_) => vec![failure::error("newer", &message)],
        Refusal::Stale { .. } => vec![failure::error("stale", &message)],
        Refusal::Held { .. } => vec![failure::error("held", &message)],
        Refusal::NothingToSend => vec![failure::error("nothing-to-send", &message)],
        Refusal::Report { .. } => vec![failure::error("view", &message)],
    };
    let mut fields = branch.fields(revision_of(held));
    if let (Refusal::Stale { blocks, .. }, Some(log)) = (refusal, log_of(held)) {
        fields["stale"] = render::blocks(log, blocks);
    }
    Failure::Refused { fields, errors }
}

mod guard;
mod parent;

#[cfg(test)]
mod tests;
