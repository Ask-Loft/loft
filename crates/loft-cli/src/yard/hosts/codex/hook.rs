//! What Codex declares as a provider, and one native hook of Codex's: its object, its event's name
//! parsed once, and the caller and the directory it names, checked before anything is read or
//! written for it. Only the adapter reads the object, and it never reaches an event whole.

use serde_json::Value;

use super::commands::Caller;
use super::state::State;
use super::{HOST, Result};
use crate::yard::hosts::translator::{Actor, CallIds, Invalid, Provider, Scene};

/// Codex as a provider of the Yard translator, with every normalized event and every counter. A
/// supported counter remains distinct from whether a usage source is currently available.
pub static PROVIDER: Provider = Provider {
    host: HOST,
    name: "Codex",
    session_variable: None,
    events: yardlog::session::adapter::EVENTS,
    usage: &yardlog::session::usage::COUNTERS,
    native_questions: false,
    native_plans: false,
    task_mirroring: true,
    call_ids: CallIds::MayRecur,
};

/// Why a hook that names no event, session or directory is refused.
const UNPLACED: &str = "a hook needs a valid session_id, absolute cwd and hook_event_name";

/// A native hook's input, its event and where it happened.
pub struct Hook(pub Value, HookKind, Scene);

/// The native hook events the adapter handles; `Other` is any it does not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HookKind {
    SessionStart,
    SubagentStart,
    UserPromptSubmit,
    PreToolUse,
    PostToolUse,
    PostCompact,
    PostModelRequest,
    Stop,
    Interrupt,
    SubagentStop,
    SessionEnd,
    Other,
}

impl HookKind {
    fn of(name: &str) -> Self {
        match name {
            "SessionStart" => Self::SessionStart,
            "SubagentStart" => Self::SubagentStart,
            "UserPromptSubmit" => Self::UserPromptSubmit,
            "PreToolUse" => Self::PreToolUse,
            "PostToolUse" => Self::PostToolUse,
            "PostCompact" => Self::PostCompact,
            "PostModelRequest" => Self::PostModelRequest,
            "Stop" => Self::Stop,
            "Interrupt" => Self::Interrupt,
            "SubagentStop" => Self::SubagentStop,
            "SessionEnd" => Self::SessionEnd,
            _ => Self::Other,
        }
    }

    /// A session's, a subagent's or a turn's start.
    pub fn starts(self) -> bool {
        matches!(
            self,
            Self::SessionStart | Self::SubagentStart | Self::UserPromptSubmit
        )
    }

    /// A turn's, a subagent's or a session's end.
    pub fn ends(self) -> bool {
        matches!(
            self,
            Self::Stop | Self::Interrupt | Self::SubagentStop | Self::SessionEnd
        )
    }

    /// An end of the caller's work, which returns its active tasks to open: a subagent's end, an
    /// interruption or the session's end. A main agent goes on after its turn, so the main
    /// agent's `Stop` is not one.
    pub fn releases(self, subagent: bool) -> bool {
        match self {
            Self::Stop => subagent,
            kind => kind.ends(),
        }
    }
}

/// The agent a hook of `kind` acts as, by its `agent_id` and `agent_type`. Codex does not
/// consistently name the subagent a tool call, a compaction or a turn's end belongs to, so such
/// a hook that names none may be any running agent's.
fn actor(value: &Value, kind: HookKind) -> Actor {
    match (value.get("agent_id"), kind) {
        (Some(id), _) => Actor::Sub {
            id: id.as_str().unwrap_or_default().to_owned(),
            kind: value["agent_type"].as_str().map(str::to_owned),
        },
        (None, HookKind::SubagentStart | HookKind::SubagentStop) => Actor::Unknown,
        (
            None,
            HookKind::PreToolUse
            | HookKind::PostToolUse
            | HookKind::PostCompact
            | HookKind::Stop
            | HookKind::Interrupt,
        ) => Actor::Unstated,
        (None, _) => Actor::Main,
    }
}

impl Hook {
    pub fn read(value: Value) -> Result<Self> {
        let text = |field: &str| value[field].as_str().unwrap_or_default();
        let name = text("hook_event_name");
        if name.is_empty() {
            return Err(UNPLACED.to_owned());
        }
        // An agent-scoped end can share its parent's session id. Normalize once
        // so task releases, usage, notifications and the worker agree on its scope.
        let kind = match (HookKind::of(name), value.get("agent_id")) {
            (HookKind::SessionEnd, Some(_)) => HookKind::SubagentStop,
            (HookKind::SubagentStop, None) => HookKind::Other,
            (kind, _) => kind,
        };
        let scene = Scene::new(
            &PROVIDER,
            text("session_id"),
            text("cwd"),
            actor(&value, kind),
        )
        .map_err(|invalid| match invalid {
            Invalid::Session | Invalid::Directory => UNPLACED.to_owned(),
            Invalid::Subagent => "a hook names an invalid agent_id".to_owned(),
        })?;
        Ok(Self(value, kind, scene))
    }

    pub fn scene(&self) -> &Scene {
        &self.2
    }
    pub fn session(&self) -> &str {
        self.2.session()
    }
    /// The Codex thread the hook runs in: its subagent's, or the session's.
    pub fn thread(&self) -> &str {
        match self.2.actor() {
            Actor::Sub { id, .. } => id,
            _ => self.session(),
        }
    }
    pub fn dir(&self) -> &str {
        self.2.dir()
    }
    /// Whether the hook names a subagent.
    pub fn is_subagent(&self) -> bool {
        matches!(self.2.actor(), Actor::Sub { .. })
    }
    /// The native event's name, as Codex gave it.
    pub fn name(&self) -> &str {
        self.0["hook_event_name"].as_str().unwrap_or_default()
    }
    pub fn kind(&self) -> HookKind {
        self.1
    }

    /// The caller the hook acts as, as the session's `state` knows it.
    pub fn caller(&self, state: &State) -> Option<Caller> {
        state.activity.agent(&self.2).as_ref().map(Caller::of)
    }
}
