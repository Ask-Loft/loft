//! Each agent's mode (the Feature "Keep each agent's mode", the decision "Each agent's mode is one
//! machine"): every agent, a session's main agent or a subagent, on any host, is in `build`,
//! `plan` or `spec`, `build` where nothing else holds. One fold over the inputs a session's events
//! and its writes of Yard Log give moves each agent between them and keeps each stretch of `plan`
//! and of `spec`. It performs no I/O: the same inputs in the same order give the same stretches.

use crate::act::{Agent, Time};

/// The mode an agent is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Everything that is neither planning nor writing the specification.
    Build,
    /// Planning: in the host's plan mode, or with a plan sent and not yet approved.
    Plan,
    /// Writing the specification: from an edit under `spec/` until `spec/` holds no change.
    Spec,
}

impl Mode {
    /// The mode's name, as the activity file writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Plan => "plan",
            Self::Spec => "spec",
        }
    }
}

/// What moves an agent between modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The host reports its plan mode entered (`true`) or left (`false`); heard for a session's
    /// main agent only.
    HostPlan(bool),
    /// An edit of a file under the tree's `spec/` starts.
    SpecEdit,
    /// A tool call ends, with `spec/` holding a change against the commit checked out or not.
    SpecState {
        /// Whether `spec/` holds a change.
        changed: bool,
    },
    /// The agent sends a `plan` block in a submission.
    PlanSent,
    /// The person approves a plan the agent presented.
    PlanApproved,
    /// The agent makes a stage `active` that was not.
    StageActive,
    /// A subagent's run ends.
    RunEnded,
}

/// A stretch of `plan` or `spec` mode of one agent, still going on where it has not ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stretch {
    pub mode: Mode,
    pub agent: Agent,
    pub started: Time,
    pub ended: Option<Time>,
}

/// Every agent's mode, and the stretches of `plan` and `spec` the inputs made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Modes {
    stretches: Vec<Stretch>,
}

impl Modes {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            stretches: Vec::new(),
        }
    }

    /// The stretches kept, in the order they started.
    #[must_use]
    pub fn stretches(&self) -> &[Stretch] {
        &self.stretches
    }

    /// The mode `agent` is in: that of its stretch still going on, else `build`.
    #[must_use]
    pub fn mode(&self, agent: &Agent) -> Mode {
        self.open(agent)
            .map_or(Mode::Build, |index| self.stretches[index].mode)
    }

    /// Moves `agent` as `input` at `at` says; gives whether anything changed.
    pub fn apply(&mut self, agent: &Agent, input: Input, at: Time) -> bool {
        let Some(next) = transition(agent, self.mode(agent), input) else {
            return false;
        };
        self.end(agent, at);
        if next != Mode::Build {
            self.stretches.push(Stretch {
                mode: next,
                agent: agent.clone(),
                started: at,
                ended: None,
            });
        }
        true
    }

    /// The index of `agent`'s stretch still going on.
    #[must_use]
    fn open(&self, agent: &Agent) -> Option<usize> {
        self.stretches
            .iter()
            .rposition(|stretch| stretch.ended.is_none() && stretch.agent.same(agent))
    }

    /// Ends `agent`'s stretch still going on at `at`.
    fn end(&mut self, agent: &Agent, at: Time) {
        if let Some(index) = self.open(agent) {
            self.stretches[index].ended = Some(at);
        }
    }
}

/// The mode `input` moves `agent`, now in `mode`, to; none where it moves it nowhere.
fn transition(agent: &Agent, mode: Mode, input: Input) -> Option<Mode> {
    let to = |from: bool, next: Mode| from.then_some(next);
    match input {
        // The host's plan mode is the session's, heard for its main agent alone, and only a
        // subagent's run ends.
        Input::HostPlan(_) if !agent.is_main() => None,
        Input::RunEnded if agent.is_main() => None,
        Input::HostPlan(true) | Input::PlanSent => to(mode != Mode::Plan, Mode::Plan),
        Input::SpecEdit => to(mode == Mode::Build, Mode::Spec),
        Input::HostPlan(false) | Input::PlanApproved => to(mode == Mode::Plan, Mode::Build),
        Input::SpecState { changed } => to(!changed && mode == Mode::Spec, Mode::Build),
        Input::StageActive | Input::RunEnded => to(mode != Mode::Build, Mode::Build),
    }
}

#[cfg(test)]
mod tests;
