//! The facts a guard reads without judgment (the Feature "Guard each mode"): what Yard Log holds
//! of the spec gate and of the plans, the tree's state root, whether the checks pass, and the
//! repository's level.

use std::path::Path;

use loftspec::lint::Severity;
use loftspec::publish::ReadTree;
use loftspec_store::repository::GitCommand;
use yardlog::body::{Body, Kind, Recorded, Verdict, View};
use yardlog::guards::{Approval, Gate, Level, Plans};
use yardlog::log::{Block, Given};
use yardlog::query::State;
use yardlog::{Agent, YardLog};

/// The level `loft.guards` names in the local configuration of the repository at `root`, and
/// the value where it names none of the three; `enforce` where git cannot tell.
pub fn level(root: &Path) -> (Level, Option<String>) {
    let value = GitCommand::default()
        .config_get(root, "loft.guards")
        .ok()
        .flatten();
    Level::read(value.as_deref())
}

/// Where the specification of the tree at `root` stands on its way through the spec gate, as
/// Yard Log `log` holds it, with the checks asked where `checks` says so.
pub fn gate(log: &YardLog, root: &Path, checks: bool) -> Gate {
    let blocks: Vec<&Block> = log.blocks().collect();
    let view = blocks
        .iter()
        .rposition(|block| spec_change(block).is_some());
    let state_root = state_root(root);
    let view_at_root = state_root.is_some()
        && view.and_then(|at| spec_change(blocks[at])?.state_root.clone()) == state_root;
    let approval = view
        .and_then(|at| {
            blocks[at + 1..]
                .iter()
                .find(|block| block.kind == Kind::Approval)
        })
        .map_or(Approval::Unsent, |block| approval(log, block));
    Gate {
        checks_pass: checks.then(|| checks_pass(root)),
        view_at_root,
        approval,
        preapproved: preapproved(log),
    }
}

/// What Yard Log's plans say for `agent`, warned already in its working stage or not.
pub fn plans(log: &YardLog, agent: &Agent, warned_in_stage: bool) -> Plans {
    let plans = || log.blocks().filter(|block| block.kind == Kind::Plan);
    let waiting = plans().any(|block| {
        decided(log, block).is_none()
            && log.root.submissions.iter().any(|submission| {
                submission.blocks.contains(&block.key)
                    && submission.state(log) == State::Open
                    && submission.sender().agent() == Some(agent)
            })
    });
    Plans {
        approved: plans().any(|block| decided(log, block) == Some(Verdict::Approved)),
        waiting,
        warned_in_stage,
    }
}

/// Where and when a block's `spec-change` view was recorded, where the block is one.
fn spec_change(block: &Block) -> Option<&Recorded> {
    match &block.current().body {
        Body::Loft(loft) if loft.view == View::SpecChange => Some(&loft.recorded),
        _ => None,
    }
}

/// The state root of the tree at `root`, where its specification reads.
fn state_root(root: &Path) -> Option<String> {
    let files = crate::stop::read_files(root).ok()?;
    let tree = ReadTree::read(&files).ok()?;
    tree.roots().ok().map(|(_, state)| state.to_string())
}

/// Whether `loft fmt --check` and `loft check --fail-on warning` pass over the tree at `root`.
fn checks_pass(root: &Path) -> bool {
    let Ok(files) = crate::stop::read_files(root) else {
        return false;
    };
    let formatted =
        loftspec::fmt::format(&files).is_ok_and(|formatted| formatted.changed.is_empty());
    formatted
        && crate::check::Report::of(&files, None)
            .is_ok_and(|report| report.outcome(Some(Severity::Warning)) == "passed")
}

/// The person's verdict on an approval or a plan, where they gave one.
fn decided(log: &YardLog, block: &Block) -> Option<Verdict> {
    match &block.counted(log)?.given {
        Given::Outcome { verdict, .. } => Some(*verdict),
        Given::Answer { .. } => None,
    }
}

/// The state of an approval: decided, sent in a submission still open, or neither.
fn approval(log: &YardLog, block: &Block) -> Approval {
    match decided(log, block) {
        Some(Verdict::Approved) => Approval::Approved,
        Some(_) => Approval::Rejected,
        None if log.root.submissions.iter().any(|submission| {
            submission.blocks.contains(&block.key) && submission.state(log) == State::Open
        }) =>
        {
            Approval::Open
        }
        None => Approval::Unsent,
    }
}

/// Whether the latest plan the person approved, by the time and then the revision of the
/// approval, pre-approves the specification's edits.
fn preapproved(log: &YardLog) -> bool {
    log.blocks()
        .filter(|block| block.kind == Kind::Plan)
        .filter_map(|block| {
            let response = block.counted(log)?;
            matches!(response.given, Given::Outcome { verdict: Verdict::Approved, .. })
                .then_some(((response.act.at, response.act.revision), block))
        })
        .max_by_key(|(when, _)| *when)
        .is_some_and(|(_, block)| {
            matches!(&block.current().body, Body::Plan(plan) if plan.preapproves_spec_edits)
        })
}
