//! What a hook of a session's main agent reports, in no host's words: what happened, in which turn and
//! of which tool call. A provider reads it from its host's own object, and the session's activity is
//! kept by it.

use serde_json::Value;

use super::fields::{Fields, Result, id, one, text};
use crate::yard::hosts::translator::{
    Code, Ended, Moment, Observation, Scene, Tool, Work, acts_for_another,
};

/// The most characters of a tool's name.
const NAME: usize = 128;

/// An event a provider serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    SessionStart,
    SessionEnd,
    Prompt,
    /// The turn ended by itself, by an error too.
    Stop,
    /// The person interrupted the turn.
    Interrupted,
    /// A tool call began or ended.
    Tool(Moved),
}

impl Event {
    /// Whether a turn or the session ends.
    pub const fn ends(self) -> bool {
        matches!(self, Self::Stop | Self::Interrupted | Self::SessionEnd)
    }
}

/// How far an event has moved its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Begins,
    Ran,
    Failed,
}

impl Moved {
    /// The exit code a shell call that is over ended with, where its `code` is clear: not a 0 of a
    /// call that failed.
    pub fn exit(self, code: Code) -> Option<i64> {
        let code = code.plain()?;
        let fits = match self {
            Self::Begins => false,
            Self::Ran => true,
            Self::Failed => code != 0,
        };
        fits.then_some(code)
    }
}

/// A tool call: the tool with the host's id for the call, what it sets out to do and how it ended.
pub struct Call<'a> {
    pub tool: Tool<'a>,
    pub work: Work,
    pub ended: Ended,
}

/// The tool a hook names with its id for the call, each under either of the two names the hosts give
/// it, which must agree. A name that can name no tool, or an id that is none, says nothing.
pub fn tool(hook: &Fields) -> Result<Tool<'_>> {
    let name = one(hook, ["tool_name", "toolName"], "the hook names two tools")?;
    let name = text(name, "the hook names no valid tool")?.filter(|name| is_name(name));
    let call = one(
        hook,
        ["tool_use_id", "toolUseId"],
        "the hook names two calls",
    )?;
    text(call, "the hook names no valid call")?;
    Ok(Tool::new(name, call.and_then(id)))
}

/// What a hook gives its tool, under either name.
pub fn input(hook: &Fields) -> Result<Option<&Value>> {
    let names = ["tool_input", "toolInput"];
    one(hook, names, "the hook gives two inputs")
}

/// Whether `name` can name a tool, as `MCP:search` does: an activity keeps it as it is.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= NAME && name.bytes().all(|byte| byte.is_ascii_graphic())
}

/// What a hook of the session's main agent reports.
pub struct Report<'a> {
    pub event: Event,
    /// The turn's id, where the hook gives it.
    pub turn: Option<&'a str>,
    /// The tool call of an [`Event::Tool`].
    pub call: Option<Call<'a>>,
    /// Whether the hook repairs a state that does not read, as one does that says where the agent
    /// works from now on. Any other leaves it as it is.
    pub repairs: bool,
}

impl<'a> Report<'a> {
    /// The id of the call the hook tells of, where it gives one.
    pub(super) fn call_id(&self) -> Option<&'a str> {
        self.call.as_ref().and_then(|call| call.tool.call())
    }

    pub(super) fn begins(&self) -> bool {
        self.event == Event::Tool(Moved::Begins)
    }

    /// The shell call that the hook comes before, by its id, which may start runs of checks.
    pub(super) fn starts_shell(&self) -> Option<&'a str> {
        let call = self.call.as_ref().filter(|_| self.begins())?;
        let shell = matches!(call.work, Work::Shell { .. });
        call.tool.call().filter(|_| shell)
    }

    /// Whether the hook comes after its call.
    pub(super) fn ends_call(&self) -> bool {
        matches!(self.event, Event::Tool(Moved::Ran | Moved::Failed))
    }

    /// Why the shell call that begins is refused whatever the guards would say of it, where it would
    /// act for another agent of the session than its main one, which runs it in `scene`.
    pub(super) fn acts_for_another(&self, scene: &Scene) -> Option<String> {
        let call = self.call.as_ref().filter(|_| self.begins())?;
        let other = acts_for_another(&call.work, scene)?;
        Some(format!(
            "`loft yard {}` would act for another agent of this session than the main agent, which \
             runs it. Leave `--agent` and `--agent-type` out: in {} only the main agent keeps \
             Yard Log.",
            other.command, scene.provider.name
        ))
    }

    /// What the hook reports as an observation in `scene`, during `turn`, with the work of its call
    /// taken out of it and why the call is `refused` before any guard judges it. The guards judge its tool calls alone: no host whose hooks each run and end
    /// is asked to hold a turn open.
    pub(super) fn observed<'b>(
        &mut self,
        scene: &'b Scene,
        turn: Option<&'b str>,
        refused: Option<String>,
    ) -> Observation<'b>
    where
        'a: 'b,
    {
        let guarded = matches!(self.event, Event::Tool(_));
        Observation {
            turn,
            guarded,
            refused,
            ..Observation::new(scene, self.moment())
        }
    }

    fn moment(&mut self) -> Moment<'a> {
        match (self.event, &mut self.call) {
            (Event::SessionEnd, _) => Moment::SessionEnd,
            (Event::Prompt, _) => Moment::TurnStart,
            (Event::Stop, _) => Moment::TurnEnd,
            (Event::Interrupted, _) => Moment::TurnInterrupted,
            (Event::Tool(Moved::Begins), Some(call)) => {
                let work = std::mem::replace(&mut call.work, Work::Other);
                Moment::ToolStart(call.tool, work)
            }
            (Event::Tool(_), Some(call)) => Moment::ToolEnd(call.tool, call.ended),
            _ => Moment::SessionStart,
        }
    }
}
