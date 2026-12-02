//! The stage an agent works in, which every part of Yard Client that asks where an agent's work
//! counts takes from here; the tasks assigned to each agent; and the spans of a task's execution,
//! derived from its immutable versions.

use crate::log::{Block, StageFile};
use crate::record::body::{Body, Task, TaskState};
use crate::{Agent, Lineage, StageKey, Time, YardLog, query};

/// One active execution attempt, closed on pause, completion or assignment handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub started: Time,
    pub ended: Option<Time>,
    pub assignee: Option<Agent>,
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
                && Lineage::default().same_or_none(span.assignee.as_ref(), task.assignee.as_ref())
        });
        if unchanged {
            continue;
        }
        if let Some(span) = spans.last_mut().filter(|span| span.ended.is_none()) {
            span.ended = Some(version.act.at);
        }
        if task.state == TaskState::Active {
            spans.push(Execution {
                started: version.act.at,
                ended: None,
                assignee: task.assignee.clone(),
            });
        }
    }
    spans
}

/// Whether an identified agent has no delegated execution, one stage, or ambiguous stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageContext {
    None,
    Stage(StageKey),
    Ambiguous,
}

/// The current tasks explicitly assigned to this exact agent identity.
pub fn assigned_to<'a>(
    log: &'a YardLog,
    agent: &'a Agent,
) -> impl Iterator<Item = (&'a StageFile, &'a Block, &'a Task)> + 'a {
    log.stages.iter().flat_map(move |file| {
        file.blocks
            .iter()
            .filter_map(move |block| match &block.current().body {
                Body::Task(task)
                    if task
                        .assignee
                        .as_ref()
                        .is_some_and(|who| log.lineage.same(who, agent)) =>
                {
                    Some((file, block, task))
                }
                _ => None,
            })
    })
}

/// A unique stage from active assignments; never guesses between distinct stages.
#[must_use]
pub fn delegation_context(log: &YardLog, agent: &Agent) -> StageContext {
    let mut context = StageContext::None;
    for (file, _, _) in
        assigned_to(log, agent).filter(|(_, _, task)| task.state == TaskState::Active)
    {
        let stage = file.stage.key.stage();
        match context {
            StageContext::None => context = StageContext::Stage(stage),
            StageContext::Stage(previous) if previous == stage => {}
            _ => return StageContext::Ambiguous,
        }
    }
    context
}

/// The agent's working stage: the stage of the task `task` names among those assigned to
/// it, else the one stage its active assigned tasks lie in, else its own active stage, else
/// its session's main agent's active stage. A named task that is not assigned to the agent,
/// or active assigned tasks in more than one stage, leave it none.
#[must_use]
pub fn working_stage(log: &YardLog, agent: &Agent, task: Option<&str>) -> Option<StageKey> {
    working(log, agent, task, true)
}

/// The stage a subagent's run starts in: as `working_stage`, without the stages it owns, so
/// that a run with no assigned task works for its session's main agent's stage as it starts.
#[must_use]
pub fn starting_stage(log: &YardLog, agent: &Agent, task: Option<&str>) -> Option<StageKey> {
    working(log, agent, task, false)
}

/// The agent's own working stage: as `working_stage`, without its session's main agent's
/// active stage, so that only a task assigned to it or a stage it opened gives it one.
#[must_use]
pub fn own_stage(log: &YardLog, agent: &Agent, task: Option<&str>) -> Option<StageKey> {
    match mine(log, agent, task, true) {
        StageContext::Stage(stage) => Some(stage),
        StageContext::Ambiguous | StageContext::None => None,
    }
}

fn working(log: &YardLog, agent: &Agent, task: Option<&str>, own: bool) -> Option<StageKey> {
    match mine(log, agent, task, own) {
        StageContext::Stage(stage) => return Some(stage),
        StageContext::Ambiguous => return None,
        StageContext::None => {}
    }
    let main = Agent::main_in(&agent.host, &agent.session);
    query::active_stages_of(log, &main)
        .next()
        .map(|stage| stage.key.stage())
}

/// What the agent's own tasks and stages say of its stage: a named or assigned task's stage,
/// or, with `own`, the stage it owns; `Ambiguous` where they leave it none, as a named task not
/// assigned to it does; `None` where they say nothing, and its main agent's stage decides.
fn mine(log: &YardLog, agent: &Agent, task: Option<&str>, own: bool) -> StageContext {
    if let Some(id) = task {
        return assigned_to(log, agent)
            .find(|(_, block, _)| block.id.as_str() == id)
            .map_or(StageContext::Ambiguous, |(file, _, _)| {
                StageContext::Stage(file.stage.key.stage())
            });
    }
    match delegation_context(log, agent) {
        StageContext::None => {}
        settled => return settled,
    }
    match query::active_stages_of(log, agent).next() {
        Some(stage) if own => StageContext::Stage(stage.key.stage()),
        _ => StageContext::None,
    }
}
