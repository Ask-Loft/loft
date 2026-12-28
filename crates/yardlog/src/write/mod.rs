//! Writing a batch: every block of it, or none. A new id is a new block with a key `loft` mints;
//! an id Yard Log holds gains a version and keeps its key and its earlier versions.

pub mod back;
pub mod pause;
pub mod published;
pub mod reached;
mod resolve;
pub mod respond;
mod rules;
pub mod runs;
pub mod settle;
pub mod ship;
pub mod split;
pub mod start;
pub mod sub_assembly;
pub mod task_change;

use std::collections::BTreeMap;

use crate::actor::act::{Act, Actor, Agent, Time};
pub use crate::assembly::Facts;
use crate::input::{Fault, Input, Request};
use crate::log::{Block, Change, Happened, StageEntry, StageFile, Submission, Version, YardLog};
use crate::record::assembly::Assembly;
use crate::record::body::{Approval, Body, Decision, Kind, Loft, Recorded, Task};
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

/// Writes a batch as [`write()`] does, with what the caller learned for an Assembly.
///
/// # Errors
///
/// As [`write()`].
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
    let plan = Plan::check(log, inputs, context, facts)?;
    let mut next = log.clone();
    let written = plan.apply(&mut next, inputs, context, reports, facts)?;
    let act = next
        .root
        .acts
        .last()
        .cloned()
        .expect("the write recorded its Act");
    // The Assembly moves first, so that a batch is held to the station it leaves the Assembly at.
    crate::assembly::advance::after_write(&mut next, inputs, &act, facts);
    let faults = rules::left((log, &next), inputs, context, facts);
    if !faults.is_empty() {
        return Err(Refusal::Faults(faults));
    }
    *log = next;
    Ok(written)
}

impl Plan {
    fn check(
        log: &YardLog,
        inputs: &[Input],
        context: &Context,
        facts: &Facts,
    ) -> Result<Self, Refusal> {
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
        faults.extend(rules::asked(log, inputs, facts));
        if !faults.is_empty() {
            return Err(Refusal::Faults(faults));
        }
        rules::held(log, &plan.existing)?;
        if let Some(base) = context.base {
            rules::stale(log, base, &plan.existing)?;
        }
        let faults = rules::assigned(log, inputs, context);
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
        // The cycle under way as the batch is written, which a version of a task records: a stage of
        // the batch that moves the Assembly on does so once every block is written.
        let under_way = log
            .assembly()
            .and_then(Assembly::current)
            .map(|cycle| cycle.key);
        let mut blocks = Vec::new();
        for input in inputs {
            let body = self.body(input, reports)?;
            let body = resolve::body(log, &self.keys, input, body, context, facts)?;
            let cycle = if matches!(body, Body::Task(_)) {
                under_way
            } else {
                None
            };
            let version = Version {
                key: VersionKey::mint(),
                act: act.clone(),
                arrived: None,
                body,
                cycle,
                repeats: None,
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
            Request::Approval(approval) => Body::Approval(Approval {
                title: approval.title.clone(),
                markdown: approval.markdown.clone(),
                gate: approval.gate.clone(),
                intent: approval.intent.over(None),
                answer: approval.answer.over(None),
            }),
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
            comments: Vec::new(),
        };
        let Some(stage) = &input.stage else {
            let unnamed = || rules::place(log, input).unwrap_or(log.stages.len());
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

/// Writes `task` as a new version of the task `key` of `log`, with `act`, recording the cycle
/// under way.
///
/// # Panics
///
/// `log` holds no block `key`.
fn push_task(log: &mut YardLog, key: BlockKey, task: Task, act: &Act) {
    let cycle = log
        .assembly()
        .and_then(Assembly::current)
        .map(|cycle| cycle.key);
    let block = block_mut(log, key).expect("the task is held");
    block.versions.push(Version {
        key: VersionKey::mint(),
        act: act.clone(),
        arrived: None,
        body: Body::Task(task),
        cycle,
        repeats: None,
    });
}

/// The block whose key is `key`, to change.
fn block_mut(log: &mut YardLog, key: BlockKey) -> Option<&mut Block> {
    log.stages.iter_mut().find_map(|file| {
        std::iter::once(&mut file.stage)
            .chain(&mut file.blocks)
            .find(|block| block.key == key)
    })
}
