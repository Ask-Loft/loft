//! Changing a task in place: the fields an adapter names are applied to the task as Yard Log
//! holds it at the write, with no revision to base the change on, through the same write and
//! rules as any batch.

use crate::actor::act::Agent;
use crate::actor::lineage::Lineage;
use crate::input::{Fault, Input, Request};
use crate::log::{StageFile, YardLog};
use crate::record::body::{Body, Task, TaskState, TaskType};
use crate::record::keys::Handle;
use crate::write::{Context, Refusal, Reports, Written, write};

/// The fields a change of a task gives; a field it leaves `None` keeps its value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskPatch {
    pub state: Option<TaskState>,
    pub title: Option<String>,
    pub detail: Option<String>,
    pub kind: Option<TaskType>,
    /// The change mirrors a native task update: it leaves a task another agent is assigned,
    /// and an unassigned task of a stage the agent does not own, as they are, and keeps the
    /// state of a done or dropped task.
    pub mirror: bool,
}

/// What a change of tasks did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskChange {
    /// It wrote a new version of each task it names, in one write.
    Changed {
        written: Written,
        tasks: Vec<Handle>,
    },
    /// It left every task as it was and wrote nothing.
    Unchanged,
}

/// Applies `patch` to the task `id` as `log` holds it, writing a new version that keeps its stage,
/// its assignee and every field the patch does not give. A patch that leaves the task as it
/// was writes nothing.
///
/// # Errors
///
/// Yard Log holds no task `id`, or the write is refused, as by the delegation rules.
pub fn change_task(
    log: &mut YardLog,
    id: &Handle,
    patch: &TaskPatch,
    context: &Context,
) -> Result<TaskChange, Refusal> {
    match log.patched(id, patch, &context.agent)? {
        Some(input) => change_tasks(log, vec![input], context),
        None => Ok(TaskChange::Unchanged),
    }
}

/// Returns each active task assigned to `agent` to `open`, keeping its assignee, in one
/// write; with none, writes nothing.
///
/// # Errors
///
/// The write is refused.
pub fn release(log: &mut YardLog, agent: &Agent, context: &Context) -> Result<TaskChange, Refusal> {
    let inputs: Vec<Input> = log
        .assigned_to(agent)
        .filter(|(_, _, task)| task.state == TaskState::Active)
        .map(|(file, block, task)| {
            let open = Task {
                state: TaskState::Open,
                ..task.clone()
            };
            input(&block.id, &file.stage.id, open)
        })
        .collect();
    change_tasks(log, inputs, context)
}

/// Writes the tasks `inputs` give in one write, with no revision to base it on, under the
/// same rules as any batch; with none, writes nothing.
///
/// # Errors
///
/// The write is refused.
pub fn change_tasks(
    log: &mut YardLog,
    inputs: Vec<Input>,
    context: &Context,
) -> Result<TaskChange, Refusal> {
    if inputs.is_empty() {
        return Ok(TaskChange::Unchanged);
    }
    let context = Context {
        base: None,
        send: false,
        ..context.clone()
    };
    let written = write(log, &inputs, &context, &Reports::new())?;
    let tasks = inputs.into_iter().map(|input| input.id).collect();
    Ok(TaskChange::Changed { written, tasks })
}

impl YardLog {
    /// The input that applies `patch` as `agent` to the task `id` as it stands, keeping its
    /// stage, its assignee and every field the patch does not give; `None` where the patch
    /// leaves the task as it was, or, mirroring, leaves it alone.
    ///
    /// # Errors
    ///
    /// Yard Log holds no task `id`.
    pub fn patched(
        &self,
        id: &Handle,
        patch: &TaskPatch,
        agent: &Agent,
    ) -> Result<Option<Input>, Refusal> {
        let (file, current) = self.task(id).ok_or_else(|| no_task(id))?;
        if patch.mirror && !mirrored(&self.lineage, file, current, agent) {
            return Ok(None);
        }
        let finished = matches!(current.state, TaskState::Done | TaskState::Dropped);
        let mut task = current.clone();
        if let Some(state) = patch.state.filter(|_| !(patch.mirror && finished)) {
            task.state = state;
        }
        if let Some(title) = &patch.title {
            task.title.clone_from(title);
        }
        if let Some(detail) = &patch.detail {
            task.detail = Some(detail.clone());
        }
        if let Some(kind) = patch.kind {
            task.kind = kind;
        }
        Ok((&task != current).then(|| input(id, &file.stage.id, task)))
    }

    /// The task `id`, with the stage that holds it.
    fn task(&self, id: &Handle) -> Option<(&StageFile, &Task)> {
        self.stages.iter().find_map(|file| {
            file.blocks
                .iter()
                .find(|block| &block.id == id)
                .and_then(|block| match &block.current().body {
                    Body::Task(task) => Some((file, task)),
                    _ => None,
                })
        })
    }
}

/// Whether a mirror by `agent` may change `task` of the stage `file`: no other agent is
/// assigned it, and an unassigned task lies in a stage `agent` owns, each by `lineage`.
fn mirrored(lineage: &Lineage, file: &StageFile, task: &Task, agent: &Agent) -> bool {
    match &task.assignee {
        Some(assignee) => lineage.same(assignee, agent),
        None => file
            .stage
            .owner()
            .is_some_and(|owner| lineage.same(owner, agent)),
    }
}

/// The input that writes `task` as the block `id` of the stage `stage`.
#[must_use]
pub fn input(id: &Handle, stage: &Handle, task: Task) -> Input {
    Input {
        id: id.clone(),
        stage: Some(stage.clone()),
        after: None,
        request: Request::Task(task),
    }
}

fn no_task(id: &Handle) -> Refusal {
    Refusal::Faults(vec![Fault {
        block: id.to_string(),
        field: "id".to_owned(),
        message: format!("Yard Log holds no task `{id}`"),
    }])
}
