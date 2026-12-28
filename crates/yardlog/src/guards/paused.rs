//! The rule that holds a paused Assembly (the Feature "Stop and resume an Assembly"): while the
//! person's pause lasts, or, for a sub-assembly, the pause by its main's return (the Feature
//! "Accept a sub-assembly's part in its main"), each tool call of an agent whose working stage lies
//! in its Yard Log is refused with why it is paused and how it resumes, whatever the repository's
//! level. The hooks let through the calls that only read and those that resume the Assembly, and
//! judge a call that acts only in another Assembly's worktree there.

use super::{Action, Breach, Rule};
use crate::modes::Mode;
use crate::record::assembly::{Assembly, Pause, PausedBy};

impl Action {
    /// Whether the pause of an Assembly holds the action, whatever else stands: an edit, a commit,
    /// a rebase, a merge or a pull of its base, or any other tool call.
    #[must_use]
    pub const fn held_by_pause(&self) -> bool {
        matches!(
            self,
            Self::Edit(_) | Self::Commit { .. } | Self::FollowBase(_) | Self::ToolCall
        )
    }
}

/// The breach of a tool call by an agent in `mode`, where `assembly` is paused.
pub(super) fn paused(mode: Mode, assembly: Option<&Assembly>) -> Option<Breach> {
    let pause = assembly?.open_pause()?;
    let (what, steps) = if matches!(pause.by, PausedBy::Main(_)) {
        by_main(pause)
    } else {
        by_person(pause)
    };
    Some(Breach {
        rule: Rule::AssemblyPaused,
        mode,
        what: what.into(),
        steps: steps.into_iter().map(str::to_owned).collect(),
    })
}

/// What a refusal says of the person's pause, and its steps.
fn by_person(pause: &Pause) -> (String, Vec<&'static str>) {
    let why = pause
        .reason
        .as_deref()
        .map_or_else(String::new, |reason| format!(" Their reason: {reason}"));
    let what = format!(
        "the person paused the Assembly at {}, and nothing is done on it until it is resumed.{why}",
        pause.deed.act.at
    );
    let steps = vec![
        "Stop, and tell the person the Assembly is paused.",
        "It resumes once the person resumes it on the Yard page, or asks you in the chat to resume it (`loft yard assembly resume`); then read Yard Log and carry on.",
    ];
    (what, steps)
}

/// What a refusal says of a sub-assembly's pause by its main's return, and its steps.
fn by_main(pause: &Pause) -> (String, Vec<&'static str>) {
    let why = pause
        .reason
        .as_deref()
        .map_or_else(String::new, |reason| format!(" The reason: {reason}"));
    let what = format!(
        "the person sent this sub-assembly's main Assembly back at {}, so the sub-assembly is \
         paused, and nothing is done on it until the person approves the main's spec diff \
         again.{why}",
        pause.deed.act.at
    );
    let steps = vec![
        "Stop, and tell the person the sub-assembly is paused while its main Assembly is sent back.",
        "It resumes by itself once the person approves the main Assembly's revised spec diff, and is not resumed by hand; then read Yard Log and carry on: where the revised spec diff changed its part, it is back at Specify to take the part again.",
    ];
    (what, steps)
}
