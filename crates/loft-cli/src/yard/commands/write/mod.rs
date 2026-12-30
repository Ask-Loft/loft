//! `loft yard write` (the Write blocks Feature): a batch of blocks, written whole or not at all.
//! An agent's first write on a branch opens its Yard Log; a batch marked with `--send` opens a
//! submission of its questions, approvals and plans. Yard Log in an older format is written in
//! this `loft`'s format with the batch, as one write.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};
use yardlog::assembly::base_move::{BaseFacts, move_waits};
use yardlog::assembly::parts;
use yardlog::input::{Fault, Input, Request, SummaryInput, Taker, read_batch, split_summaries};
use yardlog::log::Parent;
use yardlog::record::body::{Status, View};
use yardlog::record::line::StationId;
use yardlog::write::{Context, Facts, Refusal, Reports, Written};
use yardlog::{Agent, Format, Key, Time, YardLog, query};
use yardlog_store::Held;

use crate::finish::Finished;
use crate::yard::args::{ParentArg, WriteArgs};
use crate::yard::branch::{Branch, Unapplied, log_of, revision_of};
use crate::yard::caller::Caller;
use crate::yard::commands::assembly::part::Checked;
use crate::yard::commands::read::base_facts::{self, Learn};
use crate::yard::failure::{self, Failure};
use crate::yard::page::render;
use crate::yard::page::views::Views;
use crate::yard::session::guard::{Against, Judged, Pending, state_root_at};
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-write/5";
const OUTCOME: &str = "written";

/// Runs `loft yard write`, whose guards hear what `pending` gives of the events the writer's
/// adapter has yet to post.
pub fn run(root: &Path, args: WriteArgs, pending: Pending) -> Finished {
    let as_json = args.output.json();
    let written = attempt(root, args, pending).map(|fields| (OUTCOME, fields));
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
    /// Why a sub-assembly's view that holds its part passed no gate: the move of the base that
    /// waits on the person (the Feature "Follow the base").
    part_held: Option<String>,
}

fn attempt(dir: &Path, args: WriteArgs, pending: Pending) -> Result<Value, Failure> {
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
    let held = crate::yard::session::carry_on::carry_on(&branch, held, &agent, at)?;
    let (inputs, summaries) = read_inputs(&branch, &held, &batch)?;
    branch.refuse_if_merged(&held)?;
    let unknown = nodes::unknown(dir, &held, &inputs);
    if !unknown.is_empty() {
        return Err(branch.refused(&held, unknown.iter().map(fault).collect()));
    }
    let judged = guard::screen(&branch, &held, (&agent, pending), (&inputs, args.send), at)?;
    let context = Context {
        at,
        agent: agent.clone(),
        base: args.based_on,
        send: args.send,
    };
    let branch_name = branch.store.branch().to_owned();
    let base = views_base(
        (&branch, dir, &held),
        args.base.as_deref(),
        args.parent.as_ref(),
        args.default_base.as_deref(),
    )?;
    let covered = covered(&held, &inputs);
    let views = Views {
        tree: dir,
        base: &base,
        at,
        covered: &covered,
    };
    let learned = learned(&branch, &held, &views, (&inputs, args.send), &agent);
    let applied = branch.update(|current| {
        let parent = parent::settle(&branch, args.parent.as_ref(), &inputs, current.as_ref())
            .map_err(Unapplied::Failed)?;
        let base = parent::base_opened(parent, args.parent.as_ref(), &base);
        // Asked under the lock, so that the commits are those of the cycle as this write finds it.
        let facts = Facts {
            state_root: learned.state_root.clone(),
            mirrored: args.mirror,
            part: learned.part.as_ref().and_then(|part| part.held.clone()),
            base: learned.base.clone(),
            subs_at: learned.subs_at.clone(),
            ..branch
                .facts(current.as_ref(), learned.model.clone())
                .map_err(Unapplied::Failed)?
        };
        apply(
            current,
            (&branch_name, base, parent),
            (&inputs, &summaries),
            context,
            (&learned.reports, &facts),
            crate::yard::now,
        )
    })?;
    match applied {
        Ok(applied) => Ok(finished(
            &branch,
            (&agent, at),
            &judged,
            (&applied, learned.part),
        )),
        Err(refusal) => Err(refusal_of(&branch, &branch.store.read()?, &refusal)),
    }
}

/// What a write learns from the specification and git before Yard Log's lock is taken, so that no
/// other command waits on it: the report of each `loft` block, a sub-assembly's `spec-change` view
/// compared with its part, the tree's state root where the write needs it, the model of an agent
/// that decides alone, what the Assembly's base holds back, and the station of each sub-assembly a
/// gap names.
struct Learned {
    reports: Reports,
    part: Option<Checked>,
    state_root: Option<String>,
    model: Option<String>,
    base: BaseFacts,
    subs_at: BTreeMap<u32, StationId>,
}

/// What a write of `inputs` by `agent`, sent where `send` says, learns before Yard Log's lock is
/// taken, Yard Log being as `held` holds it. A sub-assembly's main is looked up once, for the part
/// and the base alike.
fn learned(
    branch: &Branch,
    held: &Held,
    views: &Views<'_>,
    (inputs, send): (&[Input], bool),
    agent: &Agent,
) -> Learned {
    let mut reports = reports(views, inputs);
    let against = log_of(held).map(|log| Against::new(branch, log));
    let part = (against.as_ref())
        .and_then(|against| part::checked(against, views, (inputs, &mut reports)));
    let holds = part.as_ref().is_some_and(|part| part.held.is_some());
    // A view that holds a sub-assembly's part passes its gate at the tree's state root only.
    let state_root = spec_root(held, inputs, send, views.tree)
        .or_else(|| holds.then(|| state_root_at(views.tree)).flatten());
    let learn = Learn::of_batch(inputs, send, holds);
    let base = (against.as_ref()).map_or_else(BaseFacts::default, |against| {
        base_facts::learned_against(against, &learn)
    });
    Learned {
        reports,
        part,
        state_root,
        model: model(inputs, agent),
        base,
        subs_at: gaps::stations(branch, held, inputs),
    }
}

/// The result of an applied write, once the write is kept as its writer's at `at` and the events
/// of its guards and of its writer's mode are posted, with the guards' warnings and a
/// sub-assembly's view compared with its part, `part`, saying where a move of the base held its
/// gate all the same.
fn finished(
    branch: &Branch,
    (agent, at): (&Agent, Time),
    judged: &[Judged],
    (applied, part): (&Applied, Option<Checked>),
) -> Value {
    wrote(agent, branch.tree(), at);
    guard::post(judged, agent, branch.tree(), at);
    post_moves(agent, branch, applied);
    let mut written = result(branch, applied);
    let warnings = guard::warnings(judged);
    if !warnings.is_empty() {
        written["warnings"] = json!(warnings);
    }
    if let Some(part) = part {
        written["part"] = part.said;
        if let Some(waits) = &applied.part_held {
            written["part"]["held"] =
                json!(format!("the gate spec approved stays unpassed: {waits}"));
        }
    }
    written
}

/// The batch's blocks and its runs' summaries, or the refusal that names every fault of either.
fn read_inputs(
    branch: &Branch,
    held: &Held,
    batch: &Value,
) -> Result<(Vec<Input>, Vec<SummaryInput>), Failure> {
    // A run's summary is no block: the batch's summaries are read apart from its blocks.
    let (blocks, summaries) = split_summaries(batch);
    match (read_batch(&blocks), summaries) {
        (Ok(inputs), Ok(summaries)) => Ok((inputs, summaries)),
        (inputs, summaries) => {
            let faults =
                (inputs.err().into_iter().flatten()).chain(summaries.err().into_iter().flatten());
            Err(branch.refused(held, faults.map(|found| fault(&found)).collect()))
        }
    }
}

/// The base branch the views compare with: the one Yard Log records, or the one this write opens
/// it on: the one `--base` names, or the parent's that `--parent` names; else as
/// [`Branch::opening_base`] finds it.
fn views_base(
    (branch, dir, held): (&Branch, &Path, &Held),
    base: Option<&str>,
    parent: Option<&ParentArg>,
    default: Option<&str>,
) -> Result<String, Failure> {
    if let Some(log) = log_of(held) {
        return Ok(log.root.base.clone());
    }
    // A wave's base branch is its parent's, however its branch was cut.
    let named = base.or(parent.map(|named| named.branch.as_str()));
    Ok(branch.opening_base(dir, named, default)?.name)
}

/// The report of each `loft` block of `inputs`, by its id. The views read the specification and
/// git, and need nothing of Yard Log: each is computed before Yard Log's lock is taken, so that no
/// other command waits on them.
fn reports(views: &Views<'_>, inputs: &[Input]) -> Reports {
    inputs
        .iter()
        .filter_map(|input| match &input.request {
            Request::Loft(request) => Some((input.id.clone(), views.report(request))),
            _ => None,
        })
        .collect()
}

/// The criteria a `trace` view of `inputs` covers beside the branch's: a main Assembly's whole
/// approved spec diff's, as Yard Log `held` holds it; read only where the batch records one.
fn covered(held: &Held, inputs: &[Input]) -> BTreeSet<Key> {
    let records_trace = (inputs.iter()).any(
        |input| matches!(&input.request, Request::Loft(request) if request.view == View::Trace),
    );
    (log_of(held).filter(|_| records_trace))
        .map(parts::criteria)
        .unwrap_or_default()
}

/// The model the writing `agent` ran on, where the batch writes a decision it took alone, which
/// records it. It is read before Yard Log's lock is taken, as the views are.
fn model(inputs: &[Input], agent: &Agent) -> Option<String> {
    let decides_alone = inputs.iter().any(|input| {
        matches!(
            input.request,
            Request::Decision {
                taken_by: Some(Taker::Agent),
                ..
            }
        )
    });
    decides_alone
        .then(|| crate::yard::session::carry_on::model_of(agent))
        .flatten()
}

/// The state root of the tree at `dir`, where a batch sends an approval to an Assembly: one that
/// serves spec approved follows a `spec-change` view of it. The tree is read before Yard Log's
/// lock is taken, as the views are.
fn spec_root(held: &Held, inputs: &[Input], send: bool, dir: &Path) -> Option<String> {
    let sends_approval = send
        && log_of(held).is_some_and(|log| log.assembly().is_some())
        && inputs
            .iter()
            .any(|input| matches!(input.request, Request::Approval(_)));
    sends_approval.then(|| state_root_at(dir)).flatten()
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

/// Applies a prepared batch, its blocks and its runs' summaries, under the branch lock, with the
/// reports of its views and what git gives an Assembly, reading its time at application.
fn apply(
    current: Option<YardLog>,
    location: (&str, &str, Option<Parent>),
    (inputs, summaries): (&[Input], &[SummaryInput]),
    mut context: Context,
    (reports, facts): (&Reports, &Facts),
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
    let written = yardlog::write::write_with(&mut log, inputs, &context, reports, facts)
        .map_err(Unapplied::Refused)?;
    yardlog::write::runs::summarize(&mut log, summaries)
        .map_err(|faults| Unapplied::Refused(Refusal::Faults(faults)))?;
    let sends_plan = written.submission.is_some()
        && inputs
            .iter()
            .any(|input| matches!(input.request, Request::Plan(_)));
    let moves = [(sends_plan, "plan.sent"), (activates, "stage.active")]
        .into_iter()
        .filter_map(|(moves, kind)| moves.then_some(kind))
        .collect();
    let part_held = (facts.part.as_ref()).and_then(|_| move_waits(&log, &facts.base));
    Ok((
        log,
        Applied {
            written,
            upgraded_from,
            moves,
            at: context.at,
            part_held,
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
        Refusal::Closed => vec![crate::yard::branch::closed(log_of(held), &message)],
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

mod gaps;
mod guard;
mod nodes;
mod parent;
mod part;

#[cfg(test)]
mod tests;
