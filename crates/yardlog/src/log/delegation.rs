//! Task execution identity, assignment guards and spans derived from immutable versions.

use crate::log::{Block, StageFile};
use crate::record::body::{Body, Task, TaskState};
use crate::{Agent, Lineage, StageKey, Time, YardLog};

pub(crate) fn unfinished(state: TaskState) -> bool {
    matches!(state, TaskState::Open | TaskState::Active)
}

pub(crate) fn same(lineage: &Lineage, left: Option<&Agent>, right: Option<&Agent>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => lineage.same(left, right),
        (None, None) => true,
        _ => false,
    }
}

/// One active execution attempt, closed on pause, completion or assignment handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execution {
    pub started: Time,
    pub ended: Option<Time>,
    pub assignee: Option<Agent>,
}

impl Block {
    /// Derives execution attempts without changing or duplicating the task's history.
    #[must_use]
    pub fn executions(&self) -> Vec<Execution> {
        let mut spans: Vec<Execution> = vec![];
        for version in self.ordered() {
            let Body::Task(task) = &version.body else {
                return vec![];
            };
            let active = spans.last().filter(|span| span.ended.is_none());
            let unchanged = active.is_some_and(|span| {
                task.state == TaskState::Active
                    && same(
                        &Lineage::default(),
                        span.assignee.as_ref(),
                        task.assignee.as_ref(),
                    )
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
}

/// Whether an identified agent has no delegated execution, one stage, or ambiguous stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageContext {
    None,
    Stage(StageKey),
    Ambiguous,
}

impl YardLog {
    /// The current tasks explicitly assigned to this exact agent identity.
    pub fn assigned_to<'a>(
        &'a self,
        agent: &'a Agent,
    ) -> impl Iterator<Item = (&'a StageFile, &'a Block, &'a Task)> + 'a {
        self.stages.iter().flat_map(move |file| {
            file.blocks
                .iter()
                .filter_map(move |block| match &block.current().body {
                    Body::Task(task)
                        if task
                            .assignee
                            .as_ref()
                            .is_some_and(|who| self.lineage.same(who, agent)) =>
                    {
                        Some((file, block, task))
                    }
                    _ => None,
                })
        })
    }

    /// A unique stage from active assignments; never guesses between distinct stages.
    #[must_use]
    pub fn delegation_context(&self, agent: &Agent) -> StageContext {
        let mut context = StageContext::None;
        for (file, _, _) in self
            .assigned_to(agent)
            .filter(|(_, _, task)| task.state == TaskState::Active)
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
}
