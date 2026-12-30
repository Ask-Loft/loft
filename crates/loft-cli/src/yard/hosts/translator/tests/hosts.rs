//! The hosts the conformance scenarios run: Codex, through its production hook, and Parley, an
//! invented host that shares nothing with it but the translator. Parley names its sessions,
//! tools and fields its own way, reports no cache writes and no compaction, mirrors no tasks and
//! keeps its state in files of its own. Claude Code, through its command hook and the Loft
//! mod's observations, joins the scenarios of what every host's agents can do alike: it names
//! every agent its hooks run for, so the scenarios of an agent left unnamed are not its. Grok
//! Build's two clients, in `grok`, and GitHub Copilot, in `copilot`, join the scenarios of a start and
//! of a tool call.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::strictness::Response;
use yardlog_store::home::Home;

use crate::yard::hosts::translator::{
    self, Activity, Actor, CallIds, Counters, Ended, Files, Moment, Observation, Provider, Scene,
    Tool, Work,
};
use crate::yard::session::guard::Pending;
use crate::yard::session::uses_loft::Acts;

/// A host whose adapter is under test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Codex,
    Parley,
    Claude,
    GrokBuild,
    GrokTerminal,
    Copilot,
}

/// Every host the scenarios hold to the same results.
pub const HOSTS: [Host; 2] = [Host::Codex, Host::Parley];

/// The hosts held to the same results where every agent is named: every host.
pub const NAMING: [Host; 3] = [Host::Codex, Host::Parley, Host::Claude];

/// What happens in a scenario, in no host's words.
#[derive(Clone, Copy)]
pub enum Happens<'a> {
    SessionStarts,
    SessionEnds,
    Prompt(&'a str),
    TurnEnds,
    Interrupted,
    SubagentStarts,
    SubagentEnds,
    /// A shell command starts, as the call of this id.
    Runs(&'a str, &'a str),
    /// An edit of files starts, as the call of this id.
    Edits(&'a str, &'a [&'a str]),
    /// The shell call of this id ends, with whether it failed, and what it gave.
    Ends(&'a str, Option<bool>, &'a str),
    /// The edit of this id ends.
    Edited(&'a str),
    /// A model request ends that took these input and output tokens.
    Requested(&'a str, u64, u64),
}

/// Who and where, for each thing that happens.
#[derive(Clone, Copy)]
pub struct At<'a> {
    pub session: &'a str,
    pub dir: &'a Path,
    pub turn: &'a str,
    pub planning: bool,
    /// The subagent the hook names, by its id and, where the hook gives it, its type.
    pub subagent: Option<(&'a str, Option<&'a str>)>,
}

/// The hosts held to the same results as a session starts: every one that gives its agent context
/// then, which the Terminal UI cannot.
pub const STARTING: [Host; 5] = [
    Host::Codex,
    Host::Parley,
    Host::Claude,
    Host::GrokBuild,
    Host::Copilot,
];

impl Host {
    pub fn named(name: &str) -> Self {
        let mut hosts = STARTING.into_iter().chain([Self::GrokTerminal]);
        hosts.find(|host| host.name() == name).unwrap()
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Codex => crate::yard::hosts::codex::HOST,
            Self::Parley => PARLEY.host,
            Self::Claude => yardlog::actor::act::CLAUDE_CODE,
            Self::GrokBuild => "grok-build",
            Self::GrokTerminal => "grok-build-tui",
            Self::Copilot => crate::yard::hosts::github_copilot::HOST,
        }
    }

    /// How the host's adapter gives the events it has yet to post, to a command's guards.
    pub fn pending(self) -> Pending {
        match self {
            Self::Parley => parley_pending,
            _ => crate::yard::hosts::pending,
        }
    }

    /// The other host.
    pub fn other(self) -> Self {
        HOSTS.into_iter().find(|host| *host != self).unwrap()
    }

    /// The file the host's adapter keeps `session` in, under the machine's `~/.yard/`.
    pub fn state(self, machine: &Path, session: &str) -> PathBuf {
        match self {
            Self::Parley => machine.join("parley").join(format!("{session}.json")),
            Self::Claude => super::claude::state(machine, session),
            Self::Codex | Self::GrokBuild | Self::GrokTerminal | Self::Copilot => {
                machine.join(self.name()).join(session).join("state.json")
            }
        }
    }

    /// The host's own hook object for what `happens`.
    pub fn hook(self, at: At, happens: Happens) -> Value {
        match self {
            Self::Codex => codex(at, happens),
            Self::Parley => parley(at, happens),
            Self::Claude => super::claude::hook(at, happens),
            Self::GrokBuild => super::grok::window(at, happens),
            Self::GrokTerminal => super::grok::terminal(at, happens),
            Self::Copilot => super::copilot::hook(at, happens),
        }
    }

    /// What the host's adapter answers its `hook` with.
    pub fn answer(self, hook: Value) -> Result<Value, String> {
        match self {
            Self::Codex => crate::yard::hosts::codex::answered(hook, false, 7411, None),
            Self::Parley => answered(&hook),
            Self::Claude => super::claude::answered(&hook),
            Self::GrokBuild | Self::GrokTerminal => super::grok::answered(&hook),
            Self::Copilot => super::copilot::answered(&hook),
        }
    }

    /// The context a reply gives the agent, where it gives one.
    pub fn context(self, reply: &Value) -> Option<&str> {
        match self {
            Self::Codex | Self::Claude => &reply["hookSpecificOutput"]["additionalContext"],
            Self::Parley => &reply["tell"],
            Self::GrokBuild | Self::GrokTerminal => &reply["additional_context"],
            Self::Copilot => &reply["additionalContext"],
        }
        .as_str()
    }

    /// Whether a reply stops what the hook began.
    pub fn stops(self, reply: &Value) -> bool {
        match self {
            Self::Codex | Self::Claude => {
                reply["hookSpecificOutput"]["permissionDecision"] == "deny"
                    || reply["decision"] == "block"
            }
            Self::Parley => reply["go"] == false,
            Self::GrokBuild => reply["permission"] == "deny",
            Self::GrokTerminal => reply["decision"] == "deny",
            Self::Copilot => reply["permissionDecision"] == "deny",
        }
    }
}

fn codex(at: At, happens: Happens) -> Value {
    let patch = |paths: &[&str]| {
        let files = paths
            .iter()
            .map(|path| format!("*** Update File: {path}\n@@\n-a\n+b\n"));
        format!(
            "*** Begin Patch\n{}*** End Patch\n",
            files.collect::<String>()
        )
    };
    let (name, more) = match happens {
        Happens::SessionStarts => ("SessionStart", json!({})),
        Happens::SessionEnds => ("SessionEnd", json!({})),
        Happens::Prompt(words) => ("UserPromptSubmit", json!({ "prompt": words })),
        Happens::TurnEnds => ("Stop", json!({})),
        Happens::Interrupted => ("Interrupt", json!({})),
        Happens::SubagentStarts => ("SubagentStart", json!({})),
        Happens::SubagentEnds => ("SubagentStop", json!({})),
        Happens::Runs(call, line) => (
            "PreToolUse",
            json!({"tool_name": "Bash", "tool_use_id": call, "tool_input": {"command": line}}),
        ),
        Happens::Edits(call, paths) => (
            "PreToolUse",
            json!({"tool_name": "apply_patch", "tool_use_id": call, "tool_input": patch(paths)}),
        ),
        Happens::Ends(call, failed, gave) => (
            "PostToolUse",
            json!({"tool_name": "Bash", "tool_use_id": call,
                "tool_response": {"output": gave, "exit_code": failed.map(i32::from)}}),
        ),
        Happens::Edited(call) => (
            "PostToolUse",
            json!({"tool_name": "apply_patch", "tool_use_id": call,
                "tool_response": {"exit_code": 0}}),
        ),
        Happens::Requested(id, input, output) => (
            "PostModelRequest",
            json!({"status": "completed", "request_id": id, "token_usage": {
                "input_tokens": input, "cached_input_tokens": 0, "output_tokens": output}}),
        ),
    };
    let mut hook = json!({
        "hook_event_name": name,
        "session_id": at.session,
        "cwd": at.dir,
        "turn_id": at.turn,
        "permission_mode": if at.planning { "plan" } else { "default" },
        "model": "a-model",
    });
    if let Some((id, kind)) = at.subagent {
        hook["agent_id"] = json!(id);
        if let Some(kind) = kind {
            hook["agent_type"] = json!(kind);
        }
    }
    merged(hook, more)
}

fn parley(at: At, happens: Happens) -> Value {
    let (verb, more) = match happens {
        Happens::SessionStarts => ("hello", json!({})),
        Happens::SessionEnds => ("goodbye", json!({})),
        Happens::Prompt(words) => ("asked", json!({ "words": words })),
        Happens::TurnEnds => ("finishing", json!({})),
        Happens::Interrupted => ("cut-off", json!({})),
        Happens::SubagentStarts => ("helper-joins", json!({})),
        Happens::SubagentEnds => ("helper-leaves", json!({})),
        Happens::Runs(call, line) => (
            "begins",
            json!({"act": "console", "ref": call, "line": line}),
        ),
        Happens::Edits(call, paths) => (
            "begins",
            json!({"act": "rewrite", "ref": call, "files": paths}),
        ),
        Happens::Ends(call, failed, gave) => (
            "ends",
            json!({"act": "console", "ref": call, "broke": failed, "gave": gave,
                "code": failed.map(i32::from)}),
        ),
        Happens::Edited(call) => (
            "ends",
            json!({"act": "rewrite", "ref": call, "broke": false}),
        ),
        Happens::Requested(id, input, output) => (
            "spent",
            json!({"id": id, "in": input, "reused": 0, "out": output}),
        ),
    };
    let hook = json!({
        "verb": verb,
        "thread": at.session,
        "folder": at.dir,
        "round": at.turn,
        "drafting": at.planning,
        "helper": at.subagent.map(|(id, kind)| json!({"name": id, "role": kind})),
    });
    merged(hook, more)
}

pub fn merged(mut hook: Value, more: Value) -> Value {
    if let (Some(fields), Value::Object(more)) = (hook.as_object_mut(), more) {
        fields.extend(more);
    }
    hook
}

static PARLEY: Provider = Provider {
    host: "parley",
    name: "Parley",
    session_variable: None,
    events: &[
        "turn.start",
        "turn.end",
        "request",
        "tool.start",
        "tool.end",
        "subagent.start",
        "subagent.end",
        "plan.start",
        "plan.end",
    ],
    usage: &["input", "cacheRead", "output"],
    native_questions: false,
    native_plans: false,
    task_mirroring: false,
    call_ids: CallIds::MayRecur,
};

/// What Parley's adapter keeps of a session.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    events: Vec<Value>,
    rules: Activity,
}

impl Kept {
    fn read(path: &Path) -> Self {
        fs::read(path).map_or_else(
            |_| Self::default(),
            |bytes| serde_json::from_slice(&bytes).unwrap(),
        )
    }
}

/// The events Parley's adapter keeps of `agent`'s session, all of them waiting.
fn parley_pending(agent: &Agent) -> (Vec<Value>, Vec<Value>) {
    let path = Host::Parley.state(Home::from_env().unwrap().dir(), &agent.session);
    (Vec::new(), Kept::read(&path).events)
}

/// `hook` as Parley's adapter meets it where another process answers `other` after its facts are
/// read and before what it comes to is kept.
pub fn raced(mut hook: Value, other: Value) -> Value {
    hook["meanwhile"] = other;
    hook
}

/// Parley's adapter: a hook in its own words, and its answer, whether to `go` on and what to
/// `tell` the agent.
fn answered(hook: &Value) -> Result<Value, String> {
    let verb = hook["verb"].as_str().unwrap_or_default();
    let scene = scene(hook, verb)?;
    if !matches!(scene.acts(), Acts::On(_)) {
        return Ok(json!({"go": true}));
    }
    let path = Host::Parley.state(Home::from_env().unwrap().dir(), scene.session());
    let mut kept = Kept::read(&path);
    let agent = kept.rules.agent(&scene);
    let turn = hook["round"].as_str();
    let mut reply = json!({"go": true});
    if let (true, Some(agent)) = (verb == "spent", &agent) {
        let at = crate::yard::clock();
        let at = loft_ports::clock::Clock::now(at).unwrap();
        let at = yardlog::Time::from_unix_seconds(at).unwrap();
        let mut request = translator::event("request", agent, scene.dir(), turn, at);
        request["tokens"] = PARLEY.tokens(&Counters {
            input: hook["in"].as_u64(),
            cache_read: hook["reused"].as_u64(),
            cache_write: hook["stored"].as_u64(),
            output: hook["out"].as_u64(),
        });
        kept.events.push(request);
    } else {
        let observation = Observation {
            turn,
            planning: hook["drafting"].as_bool(),
            ..Observation::new(&scene, moment(hook, verb, &scene))
        };
        let waiting = kept.events.clone();
        let held = || (Vec::new(), waiting.clone());
        let prepared = translator::prepare(&observation, &kept.rules, &held);
        if hook["meanwhile"].is_object() {
            answered(&hook["meanwhile"])?;
            kept = Kept::read(&path);
        }
        let translated = prepared
            .translate(&mut kept.rules)
            .map_err(|_| "the clock is unreadable".to_owned())?;
        kept.events.extend(translated.events);
        if let Some(judged) = translated.judged {
            reply["go"] = json!(judged.response() != Response::Refuse);
            if judged.response() != Response::Record {
                reply["tell"] = json!(judged.breach.message());
            }
        }
    }
    if let (true, Some(agent)) = (matches!(verb, "hello" | "helper-joins"), &agent) {
        let briefing = translator::briefing(agent, scene.dir(), 7411);
        reply["tell"] = json!(briefing.unwrap_or_default());
    }
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();
    Ok(reply)
}

/// Where Parley's hook happened. It names a helper wherever it knows of one, and says nothing
/// where it does not.
fn scene(hook: &Value, verb: &str) -> Result<Scene, String> {
    let actor = match (hook["helper"]["name"].as_str(), verb) {
        (Some(name), _) => Actor::Sub {
            id: name.to_owned(),
            kind: hook["helper"]["role"].as_str().map(str::to_owned),
        },
        (None, "helper-joins" | "helper-leaves") => Actor::Unknown,
        (None, "begins" | "ends" | "finishing" | "cut-off") => Actor::Unstated,
        (None, _) => Actor::Main,
    };
    let text = |field: &str| hook[field].as_str().unwrap_or_default();
    Scene::new(&PARLEY, text("thread"), text("folder"), actor)
        .map_err(|invalid| format!("parley: {invalid:?}"))
}

fn moment<'a>(hook: &'a Value, verb: &str, scene: &Scene) -> Moment<'a> {
    let tool = Tool::new(hook["act"].as_str(), hook["ref"].as_str());
    match verb {
        "hello" => Moment::SessionStart,
        "goodbye" => Moment::SessionEnd,
        "asked" => Moment::TurnStart,
        "finishing" => Moment::TurnEnd,
        "cut-off" => Moment::TurnInterrupted,
        "helper-joins" => Moment::SubagentStart,
        "helper-leaves" => Moment::SubagentEnd,
        "begins" => Moment::ToolStart(tool, work(hook, scene)),
        "ends" => {
            let ended = Ended {
                denied: false,
                failed: hook["broke"].as_bool(),
                shell: hook["act"] == "console",
                exit: hook["code"].as_i64(),
            };
            Moment::ToolEnd(tool, ended)
        }
        other => panic!("Parley has no verb {other}"),
    }
}

fn work(hook: &Value, scene: &Scene) -> Work {
    if let Some(line) = hook["line"].as_str() {
        return Work::shell(Some(line), None);
    }
    let files = hook["files"].as_array().into_iter().flatten();
    Work::Edit(Files {
        paths: files.filter_map(Value::as_str).map(str::to_owned).collect(),
        from: scene.real_dir(),
    })
}
