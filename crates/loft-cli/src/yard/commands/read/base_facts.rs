//! What a write, an answer, a task's change and the record of a pull request learn of an
//! Assembly's base before Yard Log's lock is taken (the Feature "Follow the base"), for the
//! base-move questions and the holds they lift: the merge base the change finds; the move the
//! branch lacks, where it touches the Assembly, measured as a read measures it; the latest change
//! of the merge base the Assembly keeps, a rebase, with the spec nodes it brought a change to that
//! the Assembly holds to; and, for each commit a base-move question names, whether the base and
//! the branch hold it, whether it is the move's tip or the rebase's new merge base or a later
//! commit, and, for a question the batch writes, the full id of the commit its name resolves to
//! and what the move up to it touches. Nothing is fetched; where git fails, nothing is learned of
//! what it would have said.

use std::collections::BTreeSet;

use yardlog::YardLog;
use yardlog::assembly::base_move::{
    Asked, BaseFacts, Moving, Rebased, answered, holds_gates, touches_any,
};
use yardlog::assembly::gates::latest_pin;
use yardlog::input::{Input, Request};
use yardlog::record::assembly::Commit;
use yardlog::record::body::{Body, TaskState, Touched};
use yardlog_store::Held;
use yardlog_store::base::Behind;

use crate::yard::branch::{Branch, log_of};
use crate::yard::session::guard::Against;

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
    log_of(held).map_or_else(BaseFacts::default, |log| {
        learned_against(&Against::new(branch, log), learn)
    })
}

/// What [`learned`] gives of the Assembly `against` measures a move against, whose main's Yard
/// Log the command's other steps share. The move the branch lacks is read only where the change
/// asks whether it touches the Assembly; a base-move question's commit is measured on its own.
pub fn learned_against(against: &Against<'_>, learn: &Learn) -> BaseFacts {
    let (branch, log) = (against.branch(), against.log());
    let wanted = learn.moving || learn.rebase || !learn.asked.is_empty();
    if !wanted || log.assembly().is_none() || log.is_closed() {
        return BaseFacts::default();
    }
    let fork = branch.git.fetched_merge_base(branch.tree(), &log.root.base);
    let Some((base, merge_base)) = fork.ok().flatten() else {
        return BaseFacts::default();
    };
    let measures_move = learn.moving && holds_gates(log);
    let moved = if measures_move {
        let moved = branch
            .git
            .moved(branch.tree(), (base.clone(), merge_base.clone()));
        let Some(moved) = moved.ok().flatten() else {
            return BaseFacts::default();
        };
        Some(moved)
    } else {
        None
    };
    let at = At {
        against,
        rebase: latest_change(log, &merge_base),
        base,
        merge_base,
        moved,
    };
    let mut facts = BaseFacts {
        merge_base: Some(at.merge_base.clone()),
        ..BaseFacts::default()
    };
    if measures_move {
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
    against: &'a Against<'a>,
    /// The base as git last fetched it, by its full reference name.
    base: String,
    /// The commit where the branch left that base.
    merge_base: String,
    /// The move the branch lacks, where the change asks whether it touches the Assembly.
    moved: Option<Behind>,
    /// The latest change of the merge base the Assembly keeps: the one it left and the one found.
    rebase: Option<(String, String)>,
}

impl At<'_> {
    /// Whether `of` holds the commit `commit`, as an ancestor or as itself; no where git cannot say.
    fn holds(&self, commit: &str, of: &str) -> bool {
        let branch = self.against.branch();
        (branch.git.holds_commit(branch.tree(), commit, of)).unwrap_or(false)
    }

    /// The commits from `from` to `to`; none where git cannot say.
    fn between(&self, (from, to): (&str, &str)) -> Vec<Commit> {
        let branch = self.against.branch();
        let commits = branch.git.between(branch.tree(), (from, to));
        commits.ok().flatten().unwrap_or_default()
    }

    /// Each commit a base-move question of Yard Log names that is `commit` or a later one.
    fn settling(&self, commit: &str) -> BTreeSet<String> {
        (named(self.against.log()).into_iter())
            .filter(|named| self.holds(commit, named))
            .collect()
    }

    /// The move the branch lacks, where it touches the Assembly: none where the base holds no
    /// commit since the merge base, which touches nothing.
    fn moving(&self) -> Option<Moving> {
        let fork = self
            .moved
            .as_ref()
            .filter(|fork| !fork.commits.is_empty())?;
        let held = self.against.held_to(&fork.merge_base);
        let measured = (self.against).measure((&fork.merge_base, &fork.tip), &fork.commits, held);
        let touched = measured.touched();
        touches_any(&touched).then(|| Moving {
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
        latest_pin(self.against.log())?;
        let held = self.against.approved_to();
        let settled_by = self.settling(to);
        if answered(self.against.log()).any(|commit| settled_by.contains(commit)) {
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

    /// What git says of the commit `named` names now, which a base-move question of the batch
    /// names: resolved to its full id first, so that the question keeps that commit whatever the
    /// name names later; nothing held by any base where git resolves it to no commit.
    fn asked(&self, named: &str) -> Asked {
        let branch = self.against.branch();
        let resolved = branch.git.commit_of(branch.tree(), named);
        let Some(commit) = resolved.ok().flatten() else {
            return Asked::default();
        };
        let held = self.holds(&commit, "HEAD");
        Asked {
            on_base: self.holds(&commit, &self.base),
            held,
            touched: self.touched_to(&commit, held),
            commit: Some(commit),
        }
    }

    /// What the move up to `commit` touches: from the merge base, where the branch lacks it; from
    /// the merge base the latest rebase left, where the branch holds it. The move the branch lacks
    /// is taken as read where `commit` is its tip.
    fn touched_to(&self, commit: &str, held: bool) -> Touched {
        let from = if held {
            match &self.rebase {
                Some((from, _)) => from.as_str(),
                None => return Touched::default(),
            }
        } else {
            self.merge_base.as_str()
        };
        let read = (self.moved.as_ref()).filter(|moved| !held && commit == moved.tip);
        let commits = match read {
            Some(moved) => moved.commits.clone(),
            None => self.between((from, commit)),
        };
        let measured = (self.against).measure(
            (from, commit),
            &commits,
            self.against.held_to(&self.merge_base),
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
