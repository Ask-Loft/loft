//! What follows from the records without being written: the answer or outcome that counts, when a
//! stage or task was listed, started and ended, the spans of a task's execution, who owns a stage,
//! and a submission's state and sender. Records are ordered by their Act's time, and by key between
//! two of one time, so two copies that hold the same records derive the same.

use crate::actor::act::{Act, Actor, Agent, Time};
use crate::actor::lineage::Lineage;
use crate::log::{Block, Happened, Response, Submission, Version, YardLog, order};
use crate::record::body::{Body, Recorded, Status, Task, TaskState, View};
use crate::record::keys::{BlockKey, Key, SubmissionKey};

/// When a stage or task was listed, and its work started and ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Times {
    pub listed: Option<Time>,
    pub started: Option<Time>,
    pub ended: Option<Time>,
}

/// Where a stage's or task's work stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Waiting,
    Under,
    Finished(u8),
}

fn progress(body: &Body) -> Option<Progress> {
    Some(match body {
        Body::Stage(stage) => match stage.status {
            Status::Planned => Progress::Waiting,
            Status::Active => Progress::Under,
            Status::Done => Progress::Finished(0),
            Status::Dropped => Progress::Finished(1),
        },
        Body::Task(task) => match task.state {
            TaskState::Open => Progress::Waiting,
            TaskState::Active => Progress::Under,
            TaskState::Done => Progress::Finished(0),
            TaskState::Dropped => Progress::Finished(1),
        },
        _ => return None,
    })
}

/// The Act of the latest version of a plan whose Markdown or `preapprovesSpecEdits` differs
/// from the one before it.
fn rewritten_at(block: &Block) -> Option<(Time, Key)> {
    let versions = block.ordered();
    versions
        .windows(2)
        .filter(|pair| match (&pair[0].body, &pair[1].body) {
            (Body::Plan(before), Body::Plan(after)) => {
                before.markdown != after.markdown
                    || before.preapproves_spec_edits != after.preapproves_spec_edits
            }
            _ => false,
        })
        .map(|pair| order(&pair[1].act, pair[1].key.key()))
        .next_back()
}

/// When a stage or task was listed, and its work started and ended; nothing for other
/// kinds.
#[must_use]
pub fn times(block: &Block) -> Times {
    let mut times = Times::default();
    let mut before = None;
    for version in block.ordered() {
        let Some(now) = progress(&version.body) else {
            return Times::default();
        };
        times.listed.get_or_insert(version.act.at);
        if now == Progress::Under {
            times.started.get_or_insert(version.act.at);
        }
        match now {
            Progress::Finished(_) if before != Some(now) => times.ended = Some(version.act.at),
            Progress::Finished(_) => {}
            _ => times.ended = None,
        }
        before = Some(now);
    }
    times
}

/// The agent that last made a stage `active`.
#[must_use]
pub fn owner(block: &Block) -> Option<&Agent> {
    block
        .ordered()
        .into_iter()
        .rev()
        .find(|version| progress(&version.body) == Some(Progress::Under))
        .and_then(|version| version.act.actor.agent())
}

/// Whether a stage is `active` now.
#[must_use]
pub fn is_active(block: &Block) -> bool {
    progress(&block.current().body) == Some(Progress::Under)
}

/// The answer or outcome of `block` that counts: the first given after it was last sent, and,
/// for a plan whose Markdown or `preapprovesSpecEdits` changed after it was decided, after
/// the change.
#[must_use]
pub fn counted<'b>(log: &YardLog, block: &'b Block) -> Option<&'b Response> {
    let reset = rewritten_at(block).max(sent_at(log, block));
    block
        .ordered_responses()
        .into_iter()
        .find(|response| reset.is_none_or(|at| order(&response.act, response.key.key()) > at))
}

/// The `spec-change` view an approval follows: the `loft` block of that view placed last before
/// the block `approval` in its stage, with where and when it was recorded.
#[must_use]
pub fn spec_view(log: &YardLog, approval: BlockKey) -> Option<(&Block, &Recorded)> {
    let (file, _) = log.block(approval)?;
    let place = file.blocks.iter().position(|block| block.key == approval)?;
    file.blocks[..place]
        .iter()
        .rev()
        .find_map(|block| match &block.current().body {
            Body::Loft(loft) if loft.view == View::SpecChange => Some((block, &loft.recorded)),
            _ => None,
        })
}

/// The `spec-change` view that the version `version` of the block `approval` followed when it was
/// written, as the write rule held it to the view placed right before it, with the one version
/// that view keeps: the `loft` block of that view placed last before `approval` in its stage among
/// those recorded by then, in the same batch or before it. A view placed before `approval` since
/// is not the one it followed, though [`spec_view`], which reads the stage as it now stands, gives
/// it.
#[must_use]
pub fn followed_view<'a>(
    log: &'a YardLog,
    approval: &Block,
    version: &Version,
) -> Option<(&'a Block, &'a Version)> {
    let (file, _) = log.block(approval.key)?;
    let place = file
        .blocks
        .iter()
        .position(|block| block.key == approval.key)?;
    let by = order(&version.act, version.key.key());
    file.blocks[..place].iter().rev().find_map(|block| {
        let view = block.current();
        let recorded = view.act == version.act || order(&view.act, view.key.key()) < by;
        match &view.body {
            Body::Loft(loft) if recorded && loft.view == View::SpecChange => Some((block, view)),
            _ => None,
        }
    })
}

/// The send of the latest submission that holds `block`.
fn sent_at(log: &YardLog, block: &Block) -> Option<(Time, Key)> {
    log.root
        .submissions
        .iter()
        .filter(|submission| submission.blocks.contains(&block.key))
        .filter_map(|submission| {
            let sent = submission
                .changes
                .iter()
                .find(|c| c.what == Happened::Sent)?;
            Some(order(&sent.act, submission.key.key()))
        })
        .max()
}

/// The state of `submission`: whichever came first of its withdrawal and the answer or
/// outcome that completed it, the withdrawal where both came in one second, and `open` while
/// neither has. Once it is no longer open it never is again.
#[must_use]
pub fn state_of(log: &YardLog, submission: &Submission) -> State {
    let recorded = |what| {
        submission
            .changes
            .iter()
            .filter(move |change| change.what == what)
            .map(|change| change.act.at)
            .min()
    };
    let withdrawn = recorded(Happened::Withdrawn);
    let answered = recorded(Happened::Answered)
        .into_iter()
        .chain(completed(log, submission));
    match (withdrawn, answered.min()) {
        (Some(withdrawn), Some(answered)) if answered < withdrawn => State::Answered,
        (Some(_), _) => State::Withdrawn,
        (None, Some(_)) => State::Answered,
        (None, None) => State::Open,
    }
}

/// When the last of the blocks of `submission` was answered or decided by the response that
/// counts, once all of them are: a plan rewritten and sent again waits for an outcome given
/// after the rewrite.
fn completed(log: &YardLog, submission: &Submission) -> Option<Time> {
    submission
        .blocks
        .iter()
        .map(|key| {
            let (_, block) = log.block(*key)?;
            counted(log, block).map(|response| response.act.at)
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max()
}

/// The stages `active` for `agent`: those it, or a session of its chain, made `active` last,
/// whatever type it names.
pub fn active_stages_of<'a>(log: &'a YardLog, agent: &'a Agent) -> impl Iterator<Item = &'a Block> {
    log.stages
        .iter()
        .map(|file| &file.stage)
        .filter(move |stage| {
            is_active(stage) && owner(stage).is_some_and(|owner| log.lineage.same(owner, agent))
        })
}

/// The task of the main Assembly whose Yard Log is `main` that names the sub-assembly `number` of
/// its split.
#[must_use]
pub fn task_for(main: &YardLog, number: u32) -> Option<&Task> {
    main.blocks().find_map(|block| match &block.current().body {
        Body::Task(task) => (task.sub_assembly.as_ref())
            .is_some_and(|sub| sub.number == number)
            .then_some(task),
        _ => None,
    })
}

/// The open submission that holds the block `key`, where one does.
#[must_use]
pub fn open_holder(log: &YardLog, key: BlockKey) -> Option<&Submission> {
    log.root.submissions.iter().find(|submission| {
        submission.blocks.contains(&key) && state_of(log, submission) == State::Open
    })
}

/// The keys of the submissions still open, in the order they were sent.
#[must_use]
pub fn open_submissions(log: &YardLog) -> Vec<SubmissionKey> {
    log.root
        .submissions
        .iter()
        .filter(|s| state_of(log, s) == State::Open)
        .map(|s| s.key)
        .collect()
}

/// Whether `block` waits on the person: an open submission holds it, and the person has not
/// answered or decided it since it was last sent.
#[must_use]
pub fn waits(log: &YardLog, block: &Block) -> bool {
    open_holder(log, block.key).is_some() && counted(log, block).is_none()
}

/// The blocks that wait on the person ([`waits`]), those of the open submissions, in the order
/// they were sent.
#[must_use]
pub fn waiting(log: &YardLog) -> Vec<&Block> {
    (open_submissions(log).into_iter())
        .filter_map(|key| log.submission(key))
        .flat_map(|submission| submission.blocks.iter().copied())
        .filter_map(|key| log.block(key).map(|(_, block)| block))
        .filter(|block| waits(log, block))
        .collect()
}

/// The ids of the blocks that wait on the person, as a refusal names them, where any wait.
#[must_use]
pub fn waiting_ids(log: &YardLog) -> Option<String> {
    let blocks = waiting(log);
    (!blocks.is_empty()).then(|| {
        (blocks.iter().map(|block| format!("`{}`", block.id)))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

/// The publish recorded after the close, where one is: a `loft` block of the `publish` view
/// recorded on a branch other than Yard Log's own.
#[must_use]
pub fn published_after_close(log: &YardLog) -> Option<&Block> {
    log.blocks().find(|block| match &block.current().body {
        Body::Loft(loft) => {
            loft.view == View::Publish
                && loft
                    .recorded
                    .branch
                    .as_ref()
                    .is_some_and(|branch| *branch != log.root.branch)
        }
        _ => false,
    })
}

/// One active execution attempt, closed on pause, completion or assignment handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub started: Time,
    pub ended: Option<Time>,
    pub assignee: Option<Agent>,
    /// The agent that worked in it: the assignee, or where there is none, the one that made the
    /// task active.
    pub by: Option<Agent>,
}

/// Derives execution attempts without changing or duplicating the task's history.
#[must_use]
pub fn executions(block: &Block) -> Vec<Execution> {
    let mut spans: Vec<Execution> = vec![];
    for version in block.ordered() {
        let Body::Task(task) = &version.body else {
            return vec![];
        };
        let active = spans.last().filter(|span| span.ended.is_none());
        let unchanged = active.is_some_and(|span| {
            task.state == TaskState::Active
                && Lineage::default().same(span.assignee.as_ref(), task.assignee.as_ref())
        });
        if unchanged {
            continue;
        }
        if let Some(span) = spans.last_mut().filter(|span| span.ended.is_none()) {
            span.ended = Some(version.act.at);
        }
        if task.state == TaskState::Active {
            let worker = task.assignee.as_ref().or_else(|| version.act.actor.agent());
            spans.push(Execution {
                started: version.act.at,
                ended: None,
                assignee: task.assignee.clone(),
                by: worker.cloned(),
            });
        }
    }
    spans
}

/// The agent that works `block`, where it is an active task: its assignee, or where it has none,
/// the one that made it active, whichever agent wrote it since.
#[must_use]
pub fn worker(block: &Block) -> Option<Agent> {
    let last = executions(block).pop()?;
    last.by.filter(|_| last.ended.is_none())
}

/// A submission's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Answered,
    Withdrawn,
}

impl State {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Answered => "answered",
            Self::Withdrawn => "withdrawn",
        }
    }
}

/// The Act of the send of `submission`, or of its latest take-up.
#[must_use]
pub fn sending(submission: &Submission) -> &Act {
    submission
        .changes
        .iter()
        .filter(|change| matches!(change.what, Happened::Sent | Happened::TakenUp))
        .max_by_key(|change| (change.act.at, change.act.revision))
        .map(|change| &change.act)
        .expect("a submission records its send")
}

/// Who `submission` counts as sent by.
#[must_use]
pub fn sender(submission: &Submission) -> &Actor {
    &sending(submission).actor
}
