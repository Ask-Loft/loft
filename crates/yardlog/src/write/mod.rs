//! Writing a batch: every block of it, or none. A new id is a new block with a key `loft` mints;
//! an id Yard Log holds gains a version and keeps its key and its earlier versions.

mod assignment;
pub mod back;
mod gated;
pub mod pause;
pub mod published;
mod resolve;
pub mod respond;
mod rules;
pub mod runs;
pub mod settle;
pub mod ship;
pub mod start;
mod stations;
pub mod task_change;

use std::collections::BTreeMap;

use crate::actor::act::{Act, Actor, Agent, Time};
pub use crate::assembly::Facts;
use crate::input::{Fault, Input, Request};
use crate::log::{Block, Change, Happened, StageEntry, StageFile, Submission, Version, YardLog};
use crate::query;
use crate::record::body::{Body, Decision, Kind, Loft, Recorded};
use crate::record::datum::Datum;
use crate::record::format::Format;
use crate::record::keys::{BlockKey, Handle, SubmissionKey, VersionKey};

/// Who writes, when, and how.
#[derive(Debug, Clone)]
pub struct Context {
    pub at: Time,
    pub agent: Agent,
    /// The revision the batch is based on: a block changed after it makes the batch refused.
    pub base: Option<u64>,
    /// Whether the batch is sent: its questions, approvals and plans open a submission.
    pub send: bool,
}

/// What a write wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub revision: u64,
    /// Each block of the batch, by its id, with its key.
    pub blocks: Vec<(Handle, BlockKey)>,
    pub submission: Option<SubmissionKey>,
}

/// Why a batch was refused; a refused batch changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("Yard Log is closed")]
    Closed,
    #[error("Yard Log is written in {0}, which is newer than {current}; a newer `loft` is needed", current = Format::CURRENT)]
    Newer(Format),
    #[error("the batch has {} faults", .0.len())]
    Faults(Vec<Fault>),
    #[error(
        "blocks of the batch were changed after revision {base}; Yard Log is at revision {revision}"
    )]
    Stale {
        base: u64,
        revision: u64,
        blocks: Vec<BlockKey>,
    },
    #[error(
        "block `{block}` is held by open submission {submission}; withdraw it to change the block"
    )]
    Held {
        block: Handle,
        submission: SubmissionKey,
    },
    #[error("the batch is marked to be sent but holds no `question`, `approval` or `plan` block")]
    NothingToSend,
    #[error("the `{view}` view of block `{block}` could not be computed: {error}")]
    Report {
        block: Handle,
        view: &'static str,
        error: String,
    },
}

/// The report of each `loft` block of a batch, by its id, computed before the write: what it
/// records, or why it could not be computed.
pub type Reports = BTreeMap<Handle, Result<(Recorded, Datum), String>>;

fn next_number(log: &YardLog) -> u32 {
    log.blocks()
        .filter_map(|block| block.number)
        .max()
        .unwrap_or(0)
        + 1
}

fn send(
    log: &mut YardLog,
    blocks: &[(Handle, BlockKey)],
    inputs: &[Input],
    act: &Act,
) -> SubmissionKey {
    let key = SubmissionKey::mint();
    let asked = inputs
        .iter()
        .zip(blocks)
        .filter(|(input, _)| input.request.kind().is_asked())
        .map(|(_, (_, key))| *key)
        .collect();
    log.root.submissions.push(Submission {
        key,
        blocks: asked,
        changes: vec![Change {
            what: Happened::Sent,
            act: act.clone(),
            arrived: None,
        }],
    });
    key
}

/// Faults for an agent left with two stages `active`, once a batch is applied: each stage the
/// batch makes `active` names the agent's other active stages, and how to set them aside in
/// the same batch.
fn active_stages(log: &YardLog, agent: &Agent, inputs: &[Input]) -> Vec<Fault> {
    let active: Vec<&Handle> = query::active_stages_of(log, agent)
        .map(|stage| &stage.id)
        .collect();
    if active.len() < 2 {
        return Vec::new();
    }
    inputs
        .iter()
        .filter(|input| active.contains(&&input.id))
        .map(|input| {
            let others: Vec<String> = active
                .iter()
                .filter(|id| ***id != input.id)
                .map(|id| format!("`{id}`"))
                .collect();
            let (stage, verb, its) = if others.len() == 1 {
                ("stage", "is", "its")
            } else {
                ("stages", "are", "their")
            };
            Fault::at(
                input,
                "status",
                format!(
                    "{stage} {} {verb} already active for this agent, which has one stage \
                     active at a time: set {its} status to `done`, `planned` or `dropped` in \
                     the same batch to make `{}` active",
                    others.join(", "),
                    input.id,
                ),
            )
        })
        .collect()
}

/// What checking a batch against Yard Log found: each id's key, minted for a new block, and
/// which ids Yard Log already holds.
struct Plan {
    keys: BTreeMap<Handle, BlockKey>,
    existing: BTreeMap<Handle, BlockKey>,
}

/// Writes a batch to `log` whole, or refuses it and changes nothing.
///
/// # Errors
///
/// The batch breaks a rule of Yard Log, a `loft` view could not be computed, or Yard Log is
/// closed or of a newer format.
pub fn write(
    log: &mut YardLog,
    inputs: &[Input],
    context: &Context,
    reports: &Reports,
) -> Result<Written, Refusal> {
    write_with(log, inputs, context, reports, &Facts::default())
}

/// Writes a batch as [`write`] does, with what the caller learned for an Assembly.
///
/// # Errors
///
/// As [`write`].
pub fn write_with(
    log: &mut YardLog,
    inputs: &[Input],
    context: &Context,
    reports: &Reports,
    facts: &Facts,
) -> Result<Written, Refusal> {
    if !log.root.format.is_known() {
        return Err(Refusal::Newer(log.root.format));
    }
    if log.is_closed() {
        return Err(Refusal::Closed);
    }
    let plan = Plan::check(log, inputs, context)?;
    let mut next = log.clone();
    let written = plan.apply(&mut next, inputs, context, reports, facts)?;
    let mut faults = active_stages(&next, &context.agent, inputs);
    faults.extend(gated::unviewed(
        &next,
        inputs,
        context.send,
        facts.state_root.as_deref(),
    ));
    faults.extend(gated::held_back(&next, inputs, context.send));
    if !faults.is_empty() {
        return Err(Refusal::Faults(faults));
    }
    let act = next
        .root
        .acts
        .last()
        .cloned()
        .expect("the write recorded its Act");
    crate::assembly::advance::after_write(&mut next, inputs, &act, facts);
    *log = next;
    Ok(written)
}

impl Plan {
    fn check(log: &YardLog, inputs: &[Input], context: &Context) -> Result<Self, Refusal> {
        let mut plan = Self {
            keys: log
                .blocks()
                .map(|block| (block.id.clone(), block.key))
                .collect(),
            existing: BTreeMap::new(),
        };
        let mut faults = Vec::new();
        for input in inputs {
            if inputs.iter().filter(|other| other.id == input.id).count() > 1 {
                faults.push(Fault::at(
                    input,
                    "id",
                    "the batch writes this id more than once",
                ));
                continue;
            }
            match log.find(&input.id) {
                Some(block) => {
                    plan.existing.insert(input.id.clone(), block.key);
                }
                None => {
                    plan.keys.insert(input.id.clone(), BlockKey::mint());
                }
            }
        }
        for input in inputs {
            faults.extend(rules::faults(log, inputs, input));
        }
        if !faults.is_empty() {
            return Err(Refusal::Faults(faults));
        }
        rules::held(log, &plan.existing)?;
        if let Some(base) = context.base {
            rules::stale(log, base, &plan.existing)?;
        }
        let faults: Vec<_> = inputs
            .iter()
            .flat_map(|input| assignment::faults(log, inputs, input, context))
            .collect();
        if !faults.is_empty() {
            return Err(Refusal::Faults(faults));
        }
        if context.send && !inputs.iter().any(|input| input.request.kind().is_asked()) {
            return Err(Refusal::NothingToSend);
        }
        Ok(plan)
    }

    /// Applies the batch to `log`, as checked.
    fn apply(
        &self,
        log: &mut YardLog,
        inputs: &[Input],
        context: &Context,
        reports: &Reports,
        facts: &Facts,
    ) -> Result<Written, Refusal> {
        let act = act(log, context.at, Actor::Agent(context.agent.clone()));
        let revision = act.revision;
        let mut blocks = Vec::new();
        for input in inputs {
            let body = self.body(input, reports)?;
            let body = resolve::body(log, &self.keys, input, body, context, facts)?;
            let version = Version {
                key: VersionKey::mint(),
                act: act.clone(),
                arrived: None,
                body,
            };
            let key = match self.existing.get(&input.id) {
                Some(key) => {
                    block_mut(log, *key)
                        .expect("checked")
                        .versions
                        .push(version);
                    *key
                }
                None => self.add(log, input, version),
            };
            blocks.push((input.id.clone(), key));
        }
        let submission = context.send.then(|| send(log, &blocks, inputs, &act));
        Ok(Written {
            revision,
            blocks,
            submission,
        })
    }

    /// The body of the block `input` writes.
    fn body(&self, input: &Input, reports: &Reports) -> Result<Body, Refusal> {
        Ok(match &input.request {
            Request::Stage(stage) => Body::Stage(stage.clone()),
            Request::Note(note) => Body::Note(note.clone()),
            Request::Question { question, .. } => Body::Question(question.clone()),
            Request::Approval(approval) => Body::Approval(approval.clone()),
            Request::Task { task, .. } => Body::Task(task.clone()),
            Request::Plan(plan) => Body::Plan(plan.clone()),
            Request::Decision {
                title,
                consequence,
                question,
                bears_on,
                ..
            } => Body::Decision(Decision {
                title: title.clone(),
                consequence: consequence.clone(),
                question: question.as_ref().map(|id| self.keys[id]),
                taken_by: None,
                bears_on: bears_on.clone(),
            }),
            Request::Loft(request) => {
                let computed = reports
                    .get(&input.id)
                    .cloned()
                    .unwrap_or_else(|| Err("no report was computed for it".to_owned()));
                let (recorded, report) = computed.map_err(|error| Refusal::Report {
                    block: input.id.clone(),
                    view: request.view.as_str(),
                    error,
                })?;
                Body::Loft(Box::new(Loft {
                    view: request.view,
                    note: request.note.clone(),
                    base: request.base.clone(),
                    decision: request.decision.clone(),
                    reasons: request.reasons.clone(),
                    recorded,
                    report,
                }))
            }
        })
    }

    /// Adds a new block, or a new stage with its file, where the batch places it.
    fn add(&self, log: &mut YardLog, input: &Input, version: Version) -> BlockKey {
        let key = self.keys[&input.id];
        let kind = input.request.kind();
        let number = (kind == Kind::Decision).then(|| next_number(log));
        let block = Block {
            key,
            id: input.id.clone(),
            kind,
            number,
            versions: vec![version],
            responses: Vec::new(),
        };
        let Some(stage) = &input.stage else {
            let unnamed = || gated::place(log, input).unwrap_or(log.stages.len());
            let at = input.after.as_ref().map_or_else(unnamed, |after| {
                log.stages
                    .iter()
                    .position(|file| &file.stage.id == after)
                    .expect("checked")
                    + 1
            });
            log.root.stages.insert(
                at,
                StageEntry {
                    key: key.stage(),
                    id: input.id.clone(),
                },
            );
            log.stages.insert(
                at,
                StageFile {
                    stage: block,
                    blocks: Vec::new(),
                    runs: Vec::new(),
                },
            );
            return key;
        };
        let file = log
            .stages
            .iter_mut()
            .find(|file| &file.stage.id == stage)
            .expect("checked");
        let at = input.after.as_ref().map_or(file.blocks.len(), |after| {
            file.blocks
                .iter()
                .position(|b| &b.id == after)
                .expect("checked")
                + 1
        });
        file.blocks.insert(at, block);
        key
    }
}

/// Brings Yard Log in an older format up to the one this `loft` writes, as one Act of
/// `actor`, and gives the format it was in; nothing where it is already current.
pub fn upgrade(log: &mut YardLog, at: Time, actor: Actor) -> Option<Format> {
    let from = upgrade_format(log)?;
    act(log, at, actor);
    Some(from)
}

/// Brings Yard Log in an older format up to the one this `loft` writes, and gives the format
/// it was in, within a change whose own Act records it, as a write's does; nothing where it
/// is already current.
pub fn upgrade_format(log: &mut YardLog) -> Option<Format> {
    let from = log.root.format;
    (from < Format::CURRENT).then(|| {
        log.root.format = Format::CURRENT;
        from
    })
}

/// The Act of the next change: it raises the revision and joins the root's Acts.
fn act(log: &mut YardLog, at: Time, actor: Actor) -> Act {
    log.root.revision += 1;
    let act = Act {
        at,
        revision: log.root.revision,
        actor,
    };
    log.root.acts.push(act.clone());
    act
}

/// The block whose key is `key`, to change.
fn block_mut(log: &mut YardLog, key: BlockKey) -> Option<&mut Block> {
    log.stages.iter_mut().find_map(|file| {
        std::iter::once(&mut file.stage)
            .chain(&mut file.blocks)
            .find(|block| block.key == key)
    })
}
