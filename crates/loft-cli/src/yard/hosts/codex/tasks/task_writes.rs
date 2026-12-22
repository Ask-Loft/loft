//! The adapter's changes of tasks, applied in-process to Yard Log as it stands under its lock,
//! as `loft yard task` applies them: no task is read before it is changed, and no change is
//! retried.

use serde_json::json;
use yardlog::write::task_change::TaskChange;

use crate::yard::hosts::codex::Result;
use crate::yard::hosts::codex::commands::{self, Caller};
use crate::yard::hosts::codex::translate::Hook;

pub fn actor_key(caller: &Caller) -> String {
    json!([caller.session, caller.agent.as_ref().map(|(id, _)| id)]).to_string()
}

/// Whether a change wrote.
pub const fn wrote(change: &TaskChange) -> bool {
    matches!(change, TaskChange::Changed { .. })
}

/// Returns the caller's active tasks to open in one write, as `loft yard task --release` does.
pub fn release(hook: &Hook, caller: &Caller, port: u16) -> Result<()> {
    commands::change_tasks(hook.dir(), caller, port, |log, context, _| {
        let change = yardlog::write::task_change::release(log, &context.agent, context)?;
        Ok((wrote(&change), ()))
    })
    .map(|_| ())
}
