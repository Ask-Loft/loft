//! The facts a guard reads without judgment (the Feature "Guard each mode"): what Yard Log holds
//! of the spec gate and of the plans, the tree's state root, whether the checks pass, and the
//! repository's level.

use std::path::Path;

use loftspec::change::publish::ReadTree;
use loftspec::codec::Files;
use loftspec::inspect::lint::Severity;
use loftspec_store::repository::GitCommand;
use yardlog::assembly::gates::{self, returned_since};
use yardlog::guards::{Action, Approval, Gate, Plans};
use yardlog::log::{Block, Given, Happened, Response};
use yardlog::modes::Mode;
use yardlog::record::body::{Body, Kind, Recorded, Verdict, View};
use yardlog::record::line::{GateId, SPEC_APPROVED};
use yardlog::strictness::Level;
use yardlog::{Act, Agent, Time, YardLog, query};

/// The level `loft.guards` names in the local configuration of the repository at `root`, and
/// the value where it names none of the three; `enforce` where git cannot tell.
pub fn level(root: &Path) -> (Level, Option<String>) {
    let value = GitCommand::default()
        .config_get(root, "loft.guards")
        .ok()
        .flatten();
    Level::read(value.as_deref())
}

/// What of the tree a guard reads: its state root, and whether the checks pass.
#[derive(Debug, Clone, Copy)]
pub struct Read {
    pub root: bool,
    pub checks: bool,
}

impl Read {
    /// What a guard reads of the tree for `actions` of an agent in `mode`, `viewed` where the
    /// write that holds them records a `spec-change` view of the tree as it now stands: only a
    /// commit of `spec/` and the rules of `spec` read where the gate stands, and the checks only
    /// for a commit of `spec/`. No rule over a rebase, a merge or a pull of the base reads either.
    pub fn of(actions: &[Action], mode: Mode, viewed: bool) -> Self {
        let commits_spec = (actions.iter())
            .any(|action| matches!(action, Action::Commit { .. }) && !action.inert());
        let gated = (actions.iter()).any(|action| !matches!(action, Action::FollowBase(_)));
        Self {
            root: gated && !viewed && (mode == Mode::Spec || commits_spec),
            checks: commits_spec,
        }
    }
}

/// Where the specification of the tree at `root` stands on its way through the spec gate, as
/// Yard Log `log` holds it, with the tree read once, and only for what `read` asks: the view
/// recorded last, by time and then revision, and the approval placed directly after it in its
/// stage, where it was sent since the view was recorded.
pub fn gate(log: &YardLog, root: &Path, read: Read) -> Gate {
    let files = (read.root || read.checks)
        .then(|| crate::stop::read_files(root).ok())
        .flatten();
    let view = log
        .stages
        .iter()
        .flat_map(|file| {
            file.blocks.iter().enumerate().filter_map(|(place, block)| {
                let recorded = spec_change(block)?;
                Some((
                    when(&block.current().act),
                    recorded,
                    file.blocks.get(place + 1),
                ))
            })
        })
        .max_by_key(|(at, _, _)| *at);
    let tree_root = files.as_ref().filter(|_| read.root).and_then(state_root);
    let view_at_root = tree_root.is_some()
        && view.and_then(|(_, recorded, _)| recorded.state_root.clone()) == tree_root;
    let pinned = GateId::parse(SPEC_APPROVED)
        .ok()
        .filter(|gate| gates::passed(log, gate))
        .and_then(|_| gates::latest_pin(log));
    let pinned_at_root =
        tree_root.is_some() && pinned.map(|pin| &pin.state_root) == tree_root.as_ref();
    let approval = view
        .and_then(|(viewed, _, next)| {
            next.filter(|block| {
                block.kind == Kind::Approval && sent(log, block).is_some_and(|at| at >= viewed)
            })
        })
        .map_or(Approval::Unsent, |block| approval(log, block));
    Gate {
        checks_pass: read.checks.then(|| files.as_ref().is_some_and(checks_pass)),
        view_at_root,
        approval,
        preapproved: preapproved(log),
        pinned_at_root,
    }
}

/// What Yard Log's plans say for `agent`, warned already in its working stage or not.
pub fn plans(log: &YardLog, agent: &Agent, warned_in_stage: bool) -> Plans {
    let plans = || log.blocks().filter(|block| block.kind == Kind::Plan);
    let waiting = plans().any(|block| {
        decided(log, block).is_none()
            && query::open_holder(log, block.key)
                .is_some_and(|submission| query::sender(submission).agent() == Some(agent))
    });
    Plans {
        approved: plans().any(|block| decided(log, block) == Some(Verdict::Approved)),
        waiting,
        warned_in_stage,
    }
}

/// Whether the tree at `root` has a state root: its specification reads and its references
/// resolve.
pub fn has_state_root(root: &Path) -> bool {
    state_root_at(root).is_some()
}

/// The state root of the tree at `root`, where its specification reads and its references
/// resolve.
pub fn state_root_at(root: &Path) -> Option<String> {
    crate::stop::read_files(root)
        .ok()
        .as_ref()
        .and_then(state_root)
}

/// The state root of the tree `files`, where its specification reads and its references
/// resolve.
fn state_root(files: &Files) -> Option<String> {
    let tree = ReadTree::read(files).ok()?;
    tree.roots().ok().map(|(_, state)| state.to_string())
}

/// When an Act was made, by its time and then its revision.
fn when(act: &Act) -> (Time, u64) {
    (act.at, act.revision)
}

/// When the block was last sent, in the latest submission that holds it, where it was.
fn sent(log: &YardLog, block: &Block) -> Option<(Time, u64)> {
    log.root
        .submissions
        .iter()
        .filter(|submission| submission.blocks.contains(&block.key))
        .filter_map(|submission| {
            let send = submission
                .changes
                .iter()
                .find(|change| change.what == Happened::Sent)?;
            Some(when(&send.act))
        })
        .max()
}

/// Where and when a block's `spec-change` view was recorded, where the block is one.
fn spec_change(block: &Block) -> Option<&Recorded> {
    match &block.current().body {
        Body::Loft(loft) if loft.view == View::SpecChange => Some(&loft.recorded),
        _ => None,
    }
}

/// Whether `loft fmt --check` and `loft check --fail-on warning` pass over the tree `files`.
fn checks_pass(files: &Files) -> bool {
    let formatted =
        loftspec::change::fmt::format(files).is_ok_and(|formatted| formatted.changed.is_empty());
    formatted
        && crate::tree::check::Report::of(files, None).is_ok_and(|report| {
            report.outcome(Some(Severity::Warning)) == crate::tree::check::PASSED
        })
}

/// The person's verdict on an approval or a plan, where they gave one: an approval given before
/// a return that unpassed the gate its block serves reads as a rejection, which the agent goes on
/// from with the return's reason.
fn decided(log: &YardLog, block: &Block) -> Option<Verdict> {
    let response = query::counted(log, block)?;
    match &response.given {
        Given::Outcome { .. } if returned_since(log, block, response) => Some(Verdict::Rejected),
        Given::Outcome { verdict, .. } => Some(*verdict),
        Given::Answer { .. } => None,
    }
}

/// The state of an approval: decided, sent in a submission still open, or neither.
fn approval(log: &YardLog, block: &Block) -> Approval {
    match decided(log, block) {
        Some(Verdict::Approved) => Approval::Approved,
        Some(_) => Approval::Rejected,
        None if query::open_holder(log, block.key).is_some() => Approval::Open,
        None => Approval::Unsent,
    }
}

/// Whether the latest approval the person gave any plan, by its time and then its revision,
/// pre-approves the specification's edits: it does while it still counts for its plan and the
/// plan pre-approves them. A plan rewritten or sent again since loses its approval
/// (`YardLog::counted`) and ends a pre-approval with it, rather than giving an earlier plan's
/// approval back; and since a change of the field resets the decision, the plan's current
/// version is the one decided. A return made since that unpassed the gate the plan serves ends
/// the pre-approval too, as a rejection would.
fn preapproved(log: &YardLog) -> bool {
    log.blocks()
        .filter(|block| block.kind == Kind::Plan)
        .flat_map(|block| {
            block
                .responses
                .iter()
                .map(move |response| (block, response))
        })
        .filter(|(_, response)| approves(response))
        .max_by_key(|(_, response)| when(&response.act))
        .is_some_and(|(block, latest)| {
            // The plan's decision since its last send or rewrite is an approval, and the latest
            // approval was given since: two approvals of one send both count.
            query::counted(log, block)
                .is_some_and(|counted| approves(counted) && when(&counted.act) <= when(&latest.act))
                && !returned_since(log, block, latest)
                && matches!(&block.current().body, Body::Plan(plan) if plan.preapproves_spec_edits)
        })
}

/// Whether the person approved in `response`.
fn approves(response: &Response) -> bool {
    matches!(
        response.given,
        Given::Outcome {
            verdict: Verdict::Approved,
            ..
        }
    )
}
