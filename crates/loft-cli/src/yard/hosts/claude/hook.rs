//! One hook object of Claude Code's, as `loft yard claude hook` reads it: the session and the
//! directory it names, checked before anything is read or written for it, the agent it names
//! where a subagent runs it, and what it reports in the Yard translator's terms.

use std::path::Path;

use serde_json::Value;
use yardlog::actor::identity::is_session_id;

use super::provider::{self, PROVIDER, SHELL};
use super::{acting, runs};
use crate::yard::args::Runner;
use crate::yard::hosts::translator::{Ended, Invalid, Launch, Moment, Observation, Scene, Tool};

/// The session start sources that give the context: every one but a compaction's.
const BRIEFED: [&str; 4] = ["startup", "resume", "clear", "fork"];

/// The events whose permission mode tells the main agent's plan mode.
const CARRY: [&str; 3] = ["UserPromptSubmit", "PostToolUse", "Stop"];

/// The tool whose end starts plan mode whatever mode the hook names.
pub const ENTER_PLAN: &str = "EnterPlanMode";

pub struct Hook {
    raw: Value,
    scene: Scene,
}

impl Hook {
    /// `raw` as a hook, refused where it names no event, a session that is no session id, a
    /// directory that is not absolute or a subagent that is no id.
    pub fn read(raw: Value) -> Result<Self, String> {
        if raw["hook_event_name"].as_str().is_none_or(str::is_empty) {
            return Err("the hook names no `hook_event_name`".to_owned());
        }
        let text = |field: &str| raw[field].as_str().unwrap_or_default();
        // A compaction is of the session's conversation, the main agent's, whichever agent the
        // hook names.
        let agent = raw["agent_id"]
            .as_str()
            .filter(|_| raw["hook_event_name"] != "PostCompact");
        let actor = provider::actor(agent, raw["agent_type"].as_str());
        let no_agent = || format!("`agent_id` is no agent id: {}", raw["agent_id"]);
        let scene =
            Scene::new(&PROVIDER, text("session_id"), text("cwd"), actor).map_err(|invalid| {
                match invalid {
                    Invalid::Session => {
                        format!("`session_id` is no session id: {}", raw["session_id"])
                    }
                    Invalid::Directory => format!("`cwd` is no absolute directory: {}", raw["cwd"]),
                    Invalid::Subagent => no_agent(),
                }
            })?;
        // One that is no text, or that a compaction names, is no part of the scene.
        let agent = raw.get("agent_id");
        if agent.is_some_and(|id| !id.as_str().is_some_and(is_session_id)) {
            return Err(no_agent());
        }
        Ok(Self { raw, scene })
    }

    /// The hook's event, such as `SessionStart`.
    pub fn event(&self) -> &str {
        self.raw["hook_event_name"].as_str().unwrap_or_default()
    }

    /// A text field of the hook, where it has one.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.raw[name].as_str()
    }

    /// The hook's whole object.
    pub const fn raw(&self) -> &Value {
        &self.raw
    }

    pub const fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Whether a subagent runs the hook.
    pub fn is_subagent(&self) -> bool {
        self.field("agent_id").is_some()
    }

    pub fn session(&self) -> &str {
        self.scene.session()
    }

    pub fn dir(&self) -> &Path {
        Path::new(self.scene.dir())
    }

    /// The agent that runs the hook, as a `loft yard` command names it.
    pub fn runner(&self) -> Runner {
        Runner::from(&self.agent())
    }

    /// The agent that runs the hook, as Yard Log names it: the subagent its `agent_id` names,
    /// else the session's main agent.
    pub fn agent(&self) -> yardlog::Agent {
        self.scene.caller()
    }

    /// Whether the hook is a session start that gives the context: one of every source but a
    /// compaction's.
    pub fn briefs(&self) -> bool {
        let source = self.field("source").unwrap_or_default();
        self.event() == "SessionStart" && BRIEFED.contains(&source)
    }

    /// Whether the session ends or starts, anew or again under its id, rather than goes on: a
    /// compaction starts it only for Claude Code.
    pub fn renews(&self) -> bool {
        let starts = self.event() == "SessionStart" && self.field("source") != Some("compact");
        (starts || self.event() == "SessionEnd") && !self.is_subagent()
    }

    /// Whether the hook ends the main agent's `EnterPlanMode`, which starts plan mode.
    pub fn enters_plan(&self) -> bool {
        self.event() == "PostToolUse"
            && self.field("tool_name") == Some(ENTER_PLAN)
            && !self.is_subagent()
    }

    /// What the hook reports, where the translator hears it: Claude Code's events in Yard's
    /// terms. Its command hooks give no turn's id; the main agent's plan mode is told by the
    /// permission mode its prompts, tool ends and turn ends carry, and by `EnterPlanMode`.
    pub fn observation(&self) -> Option<Observation<'_>> {
        let tool = Tool::new(self.field("tool_name"), self.field("tool_use_id"));
        let ended = |failed| Ended {
            failed: Some(failed),
            shell: tool.name() == Some(SHELL),
            exit: runs::exit(&self.raw, failed),
        };
        let (mut refused, mut launch) = (None, None);
        let moment = match self.event() {
            "SessionStart" => Moment::SessionStart,
            "SessionEnd" if self.is_subagent() => Moment::SubagentEnd,
            "SessionEnd" => Moment::SessionEnd,
            "SubagentStart" => Moment::SubagentStart,
            "UserPromptSubmit" => Moment::TurnStart,
            "Stop" => Moment::TurnEnd,
            "PostCompact" => Moment::Compaction,
            "PreToolUse" => {
                let work =
                    provider::work(tool.name(), &self.raw["tool_input"], &self.scene.real_dir());
                refused = acting::refusal(&work, &self.scene);
                launch = Launch::read(tool.name(), &self.raw["tool_input"]);
                Moment::ToolStart(tool, work)
            }
            "PostToolUse" => Moment::ToolEnd(tool, ended(false)),
            "PostToolUseFailure" => Moment::ToolEnd(tool, ended(true)),
            _ => return None,
        };
        let carried = CARRY.contains(&self.event()) && !self.is_subagent();
        let mode = self.field("permission_mode").filter(|_| carried);
        let planning = if self.enters_plan() {
            Some(true)
        } else {
            mode.map(|mode| mode == "plan")
        };
        let kept_going = (self.event() == "Stop").then(|| self.raw["stop_hook_active"] == true);
        Some(Observation {
            planning,
            kept_going,
            refused,
            launch,
            // The mod tells what a call reads: nothing the command hooks post does.
            reads: false,
            ..Observation::new(&self.scene, moment)
        })
    }
}
