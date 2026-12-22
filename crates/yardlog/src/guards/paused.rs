//! The rule that holds an Assembly the person paused (the Feature "Stop and resume an
//! Assembly"): while the pause lasts, each tool call of an agent whose working stage lies in its
//! Yard Log is refused with why it is paused and how it resumes, whatever the repository's level.
//! The hooks let through the calls of Yard's tools that read Yard Log or resume the Assembly.

use super::{Action, Breach, Rule};
use crate::modes::Mode;
use crate::record::assembly::Assembly;

impl Action {
    /// Whether the pause of an Assembly holds the action, whatever else stands: an edit, a commit or
    /// any other tool call.
    #[must_use]
    pub const fn held_by_pause(&self) -> bool {
        matches!(self, Self::Edit(_) | Self::Commit { .. } | Self::ToolCall)
    }
}

/// The breach of a tool call by an agent in `mode`, where the person paused `assembly`.
pub(super) fn paused(mode: Mode, assembly: Option<&Assembly>) -> Option<Breach> {
    let pause = assembly?.open_pause()?;
    let why = pause
        .reason
        .as_deref()
        .map_or_else(String::new, |reason| format!(" Their reason: {reason}"));
    Some(Breach {
        rule: Rule::AssemblyPaused,
        mode,
        what: format!(
            "the person paused the Assembly at {}, and nothing is done on it until it is resumed.{why}",
            pause.deed.act.at
        )
        .into(),
        steps: vec![
            "Stop, and tell the person the Assembly is paused.".to_owned(),
            "It resumes once the person resumes it on the Yard page, or asks you in the chat to resume it (`loft yard assembly resume`); then read Yard Log and carry on."
                .to_owned(),
        ],
    })
}
