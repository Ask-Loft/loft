//! What a write, an answer, a task's change and the record of a pull request learn of an
//! Assembly's base before Yard Log's lock is taken (the Feature "Follow the base"), for the
//! base-move questions and the holds they lift: the merge base the change finds; the move the
//! branch lacks, where it touches the Assembly, measured as a read measures it; the latest change
//! of the merge base the Assembly keeps, a rebase, with the spec nodes it brought a change to that
//! the Assembly holds to; and, for each commit a base-move question names, whether the base and
//! the branch hold it, whether it is the move's tip or the rebase's new merge base or a later
//! commit, and, for a question the batch writes, what the move up to it touches. Nothing is
//! fetched; where git fails, nothing is learned of what it would have said.

use std::collections::BTreeSet;

use yardlog::YardLog;
use yardlog::assembly::base_move::{Asked, BaseFacts, Moving, Rebased, answered, holds_gates};
use yardlog::input::{Input, Request};
use yardlog::record::assembly::Commit;
use yardlog::record::body::{Body, TaskState, Touched};
use yardlog_store::Held;
use yardlog_store::base::Behind;

use super::behind::{Against, main_of};
use crate::yard::branch::{Branch, log_of};

/// What a change asks to learn of the Assembly's base.
#[derive(Debug, Clone, Default)]
pub struct Learn {
    /// Whether the change may pass a gate or send a block that serves one, which a move the
    /// branch lacks holds.
    pub moving: bool,
    /// Whether the change may make a task active or send a block that serves a gate, which a
    /// rebase holds.
    pub rebase: bool,
    /// The commits the base-move questions the change writes name.
    pub asked: Vec<String>,
}

impl Learn {
    /// What a batch of `inputs`, sent where `send` says, asks to learn: the move where it sends,
    /// or where `gated` says it may pass a gate otherwise; the rebase where it sends or makes a
    /// task active; and the commit of each base-move question it writes.
    pub fn of_batch(inputs: &[Input], send: bool, gated: bool) -> Self {
        let activates = inputs.iter().any(|input| {
            matches!(&input.request, Request::Task { task, .. } if task.state == TaskState::Active)
        });
        let asked = (inputs.iter())
            .filter_map(|input| match &input.request {
                Request::Question {
                    base_move: Some(commit),
                    ..
                } => Some(commit.clone()),
                _ => None,
            })
            .collect();
        Self {
            moving: send || gated,
            rebase: send || activates,
            asked,
        }
    }
}

/// What `branch`'s git and specification say of the base of the Assembly Yard Log `held` holds,
/// as `learn` asks; nothing for a plain or closed Yard Log, or where git gives no position against
/// the base.
pub fn learned(branch: &Branch, held: &Held, learn: &Learn) -> BaseFacts {
    let wanted = learn.moving || learn.rebase || !learn.asked.is_empty();
    let log = log_of(held).filter(|log| wanted && log.assembly().is_some() && !log.is_closed());
    let Some(log) = log else {
        return BaseFacts::default();
    };
    let fork = branch.git.behind(branch.tree(), &log.root.base);
    let Some(fork) = fork.ok().flatten() else {
        return BaseFacts::default();
    };
    let main = main_of(branch, log);
    let at = At {
        branch,
        log,
        fork: &fork,
        against: Against::new(branch, log, main.as_ref()),
        rebase: latest_change(log, &fork.merge_base),
    };
    let mut facts = BaseFacts {
        merge_base: Some(fork.merge_base.clone()),
        ..BaseFacts::default()
    };
    if learn.moving && holds_gates(log) {
        facts.moving = at.moving();
    }
    if learn.rebase {
        facts.rebased = at.rebased();
    }
    for commit in &learn.asked {
        facts.asked.insert(commit.clone(), at.asked(commit));
    }
    facts
}

/// An Assembly's position against its base, as a change learns it.
struct At<'a> {
    branch: &'a Branch,
    log: &'a YardLog,
    fork: &'a Behind,
    against: Against<'a>,
    /// The latest change of the merge base the Assembly keeps: the one it left and the one found.
    rebase: Option<(String, String)>,
}

impl At<'_> {
    /// Whether `of` holds the commit `commit`, as an ancestor or as itself; no where git cannot say.
    fn holds(&self, commit: &str, of: &str) -> bool {
        (self.branch.git.holds_commit(self.branch.tree(), commit, of)).unwrap_or(false)
    }

    /// The commits from `from` to `to`; none where git cannot say.
    fn between(&self, (from, to): (&str, &str)) -> Vec<Commit> {
        let commits = self.branch.git.between(self.branch.tree(), (from, to));
        commits.ok().flatten().unwrap_or_default()
    }

    /// Each commit a base-move question of Yard Log names that is `commit` or a later one.
    fn settling(&self, commit: &str) -> BTreeSet<String> {
        (named(self.log).into_iter())
            .filter(|named| self.holds(commit, named))
            .collect()
    }

    /// The move the branch lacks, where it touches the Assembly.
    fn moving(&self) -> Option<Moving> {
        let fork = self.fork;
        let held = self.against.held_to(&fork.merge_base);
        let measured = (self.against).measure((&fork.merge_base, &fork.tip), &fork.commits, held);
        let touched = measured.touched();
        let any = !touched.files.is_empty() || !touched.nodes.is_empty();
        any.then(|| Moving {
            tip: fork.tip.clone(),
            touched,
            settled_by: self.settling(&fork.tip),
        })
    }

    /// The latest rebase, where it brought a change to a spec node the Assembly holds to. One made
    /// before the Assembly has an approved spec diff holds nothing, and one that an answer of the
    /// person to a base-move question settles already is not measured.
    fn rebased(&self) -> Option<Rebased> {
        let (from, to) = self.rebase.as_ref()?;
        let held = self.against.approved_to();
        held.diff.as_ref()?;
        let settled_by = self.settling(to);
        if answered(self.log).any(|commit| settled_by.contains(commit)) {
            return None;
        }
        let commits = self.between((from, to));
        let measured = self.against.measure((from, to), &commits, held);
        let nodes = measured.touched().nodes;
        (!nodes.is_empty()).then(|| Rebased {
            from: from.clone(),
            to: to.clone(),
            nodes,
            settled_by,
        })
    }

    /// What git says of `commit`, which a base-move question of the batch names.
    fn asked(&self, commit: &str) -> Asked {
        let held = self.holds(commit, "HEAD");
        Asked {
            on_base: self.holds(commit, &self.fork.base),
            held,
            touched: self.touched_to(commit, held),
        }
    }

    /// What the move up to `commit` touches: from the merge base, where the branch lacks it; from
    /// the merge base the latest rebase left, where the branch holds it.
    fn touched_to(&self, commit: &str, held: bool) -> Touched {
        let fork = self.fork;
        let from = if held {
            match &self.rebase {
                Some((from, _)) => from.as_str(),
                None => return Touched::default(),
            }
        } else {
            fork.merge_base.as_str()
        };
        let commits = if !held && commit == fork.tip {
            fork.commits.clone()
        } else {
            self.between((from, commit))
        };
        let measured = (self.against).measure(
            (from, commit),
            &commits,
            self.against.held_to(&fork.merge_base),
        );
        measured.touched()
    }
}

/// The latest change of the merge base the Assembly whose Yard Log is `log` keeps, from the one it
/// left to the one it found, where the merge base `found` is the latest: a change no write has
/// kept yet, else the last the Assembly keeps.
fn latest_change(log: &YardLog, found: &str) -> Option<(String, String)> {
    let kept = &log.assembly()?.merge_bases;
    let last = kept.last()?;
    if last.commit != found {
        return Some((last.commit.clone(), found.to_owned()));
    }
    let before = kept.len().checked_sub(2)?;
    Some((kept[before].commit.clone(), last.commit.clone()))
}

/// The commit each base-move question of `log` names, each once.
fn named(log: &YardLog) -> BTreeSet<String> {
    (log.blocks())
        .filter_map(|block| match &block.current().body {
            Body::Question(question) => question.base_move.as_ref().map(|m| m.commit.clone()),
            _ => None,
        })
        .collect()
}
