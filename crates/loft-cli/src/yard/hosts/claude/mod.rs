//! `loft yard claude hook` (the Claude Yard hook Feature): reads one hook object of Claude
//! Code's and answers it as Claude Code reads a command hook's output. The Loft plugin's command
//! hooks run it where Claude Code's built-in guard passes over a user's mod's hooks, and
//! everywhere else alike, so that it alone serves what the mod cannot hear there: the context as
//! a session or a subagent starts, the continuation of a session after `/clear` or a resume, the
//! main agent's plan mode, compactions and the page's decision of a plan.
//! A hook it does not serve, or one it cannot serve because Yard Log or the page server cannot be
//! reached, it answers with nothing, so that Claude Code goes on as it would without the plugin;
//! so it answers every hook whose working tree does not use Loft, writing nothing (`uses_loft`).
//! A session in which Yard Client waits to be asked is answered by `waiting` until it asks.

mod acting;
mod guard;
mod handoff;
mod hook;
mod mode;
mod plan;
mod runs;
mod spec;
mod store;
mod waiting;

use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde_json::{Value, json};
use yardlog::Time;
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::json;
use crate::out::format::Output;
use crate::stop::Stop;
use crate::yard::page::post::{Delivery, deliver, to_running};
use crate::yard::serve::Startup;
use crate::yard::session::request;
use crate::yard::session::uses_loft::{self, Acts};
use hook::Hook;

const SCHEMA: &str = "loft-yard-claude-hook/4";

/// What the context adds to the briefing for Claude Code: the tool the agent reads with.
const FOOTER: &str = "Read Yard Log with `yard_read` before writing.";

/// The session start sources that give the context: every one but a compaction's.
const BRIEFED: [&str; 4] = ["startup", "resume", "clear", "fork"];

#[derive(Subcommand)]
pub enum Action {
    /// Read a Claude Code hook object and print Claude Code's output for it.
    Hook(Input),
}

#[derive(Args)]
pub struct Input {
    /// The hook object, or - for standard input.
    #[arg(long = "input", default_value = "-", value_name = "FILE")]
    source: PathBuf,
    /// Relay an adapter request over a verified local connection.
    #[arg(long,hide=true,value_parser=["/api/events","/api/register","/api/heard"])]
    post: Option<String>,
    /// The id of the Claude Code process that runs the hook, by which a session's end hands it on
    /// to the session start that continues it.
    #[arg(long, value_name = "PID")]
    host_pid: Option<u32>,
    /// The page server's port, named where no page server runs.
    #[arg(long, default_value_t = crate::yard::args::DEFAULT_PORT)]
    port: u16,
    #[command(flatten)]
    output: Output,
}

pub fn run(action: Action) -> Finished {
    let Action::Hook(input) = action;
    if let Some(path) = &input.post {
        return relay(&input, path);
    }
    let answered = crate::yard::input::json(&input.source)
        .map_err(super::codex::message)
        .and_then(Hook::read)
        .map(|hook| answer(&hook, &input));
    match answered {
        Ok(output) => {
            if input.output.json() {
                json::print(&json::result(
                    SCHEMA,
                    "handled",
                    json!({"hookOutput": output}),
                    vec![],
                ));
            } else if output != json!({}) {
                json::print(&output);
            }
            Finished::success("handled")
        }
        Err(message) => Stop::one("claude-hook", message).exit(SCHEMA, input.output.json()),
    }
}

fn relay(input: &Input, path: &str) -> Finished {
    let output = crate::yard::input::json(&input.source)
        .ok()
        .and_then(|body| {
            let home = yardlog_store::home::Home::from_env()?;
            // Event recording can wait on git and the log. Verification stays bounded
            // to one second even if the answer has longer to arrive.
            let seconds = if path == "/api/events" { 30 } else { 1 };
            let limit = std::time::Duration::from_secs(seconds);
            let Delivery::Answered(200, bytes) = deliver(
                &home,
                crate::yard::page::running(&home).ok()??.port,
                path,
                &body,
                limit,
            ) else {
                return None;
            };
            serde_json::from_slice::<Value>(&bytes).ok()
        });
    let Some(answer) = output else {
        return Stop::one(
            "claude-hook",
            "The verified Yard server did not accept the post.".into(),
        )
        .exit(SCHEMA, input.output.json());
    };
    let answer = if path == "/api/events" {
        json!({})
    } else {
        answer
    };
    if input.output.json() {
        json::print(&json::result(
            SCHEMA,
            "posted",
            json!({"answer":answer}),
            Vec::new(),
        ));
    }
    Finished::success("posted")
}

/// Claude Code's output for `hook`: empty where the hook asks for none or cannot be served, and
/// where its working tree does not use Loft, before anything is read or written for it; and what
/// a session in which Yard Client waits is told.
fn answer(hook: &Hook, input: &Input) -> Value {
    let Ok(at) = crate::yard::now() else {
        return json!({});
    };
    // A session's start is observed before its working tree is checked, so that a later stop wins.
    let startup = (hook.event() == "SessionStart"
        && hook.field("source") == Some("startup")
        && hook.field("agent_id").is_none())
    .then(Startup::observe)
    .flatten();
    if continues_served(hook, input, at) {
        let acts = || uses_loft::of(hook.dir(), Some(&hook.agent()));
        let startup = startup.filter(|_| matches!(acts(), Acts::On(_)));
        return serve(hook, input, at, startup);
    }
    match uses_loft::of(hook.dir(), Some(&hook.agent())) {
        Acts::Off => json!({}),
        Acts::Waits(_) if waiting::asks(hook) => asked(hook, input, at),
        Acts::Waits(_) => waiting::answer(hook),
        Acts::On(_) => serve(hook, input, at, startup),
    }
}

/// Claude Code's output for the `hook` by which its session asks for Yard: the session is
/// recorded as one that asked, the hook is served as any other of it, and the agent is given the
/// briefing a session start gives. Nothing where the session cannot be recorded, since its later
/// hooks would not be served.
fn asked(hook: &Hook, input: &Input, at: Time) -> Value {
    let recorded =
        Home::from_env().is_some_and(|home| request::record(&home, &hook.agent(), at).is_ok());
    if !recorded {
        return json!({});
    }
    let answered = serve(hook, input, at, None);
    if answered == json!({}) {
        context(hook, input.port)
    } else {
        answered
    }
}

/// Claude Code's output for a `hook` that Yard Client serves; a session's `startup`, where its
/// working tree uses Loft, lets automatic starts of the page server go on.
fn serve(hook: &Hook, input: &Input, at: Time, startup: Option<Startup>) -> Value {
    match hook.event() {
        "SessionStart" => {
            let source = hook.field("source").unwrap_or_default();
            if !BRIEFED.contains(&source) {
                return json!({});
            }
            if let Some(startup) = startup {
                let _ = startup.admit(yardlog::actor::act::CLAUDE_CODE, hook.session());
            }
            if let Some(pid) = input.host_pid {
                let _ = handoff::take(hook, pid, at);
            }
            context(hook, input.port)
        }
        "SubagentStart" => context(hook, input.port),
        "PreToolUse" => guard::before_tool(hook, at),
        "SessionEnd" if hook.field("agent_id").is_none() => {
            if let Some(pid) = input.host_pid {
                let _ = handoff::leave(hook, pid, at);
            }
            let _ = mode::forget(hook);
            let _ = spec::forget(hook);
            guard::forget(hook);
            runs::forget(hook);
            json!({})
        }
        "PostCompact" => {
            to_running(&hook.main_event("compaction", at));
            json!({})
        }
        "PermissionRequest" => plan::decide(hook, input.port),
        "PostToolUseFailure" => {
            runs::end(hook);
            let events: Vec<Value> = spec::heard(hook, at)
                .ok()
                .flatten()
                .into_iter()
                .chain(guard::after_tool(hook, at))
                .collect();
            if !events.is_empty() {
                to_running(&Value::Array(events));
            }
            json!({})
        }
        event if mode::CARRY.contains(&event) => {
            let kept = if event == "Stop" {
                guard::before_stop(hook, at)
            } else {
                json!({})
            };
            let mode = mode::heard(hook).ok().flatten();
            let committed = if event == "PostToolUse" {
                runs::end(hook);
                guard::after_tool(hook, at)
            } else {
                Vec::new()
            };
            let events: Vec<Value> = mode
                .map(|kind| hook.main_event(kind, at))
                .into_iter()
                .chain(spec::heard(hook, at).ok().flatten())
                .chain(committed)
                .collect();
            if !events.is_empty() {
                to_running(&Value::Array(events));
            }
            kept
        }
        _ => json!({}),
    }
}

/// Whether `hook` starts a session that continues one Yard Client served, whose hand-off is not
/// yet taken: it is served whatever its working tree holds.
fn continues_served(hook: &Hook, input: &Input, at: Time) -> bool {
    hook.event() == "SessionStart"
        && input
            .host_pid
            .is_some_and(|pid| handoff::pending(hook, pid, at))
}

/// The calling agent's briefing as context, followed by the line that tells it how to read Yard
/// Log; empty where Yard Log cannot be read.
fn context(hook: &Hook, port: u16) -> Value {
    let Ok(read) = crate::yard::commands::read::briefing_of(hook.dir(), hook.runner(), port) else {
        return json!({});
    };
    let Some(text) = read["context"]["text"].as_str() else {
        return json!({});
    };
    json!({"hookSpecificOutput": {
        "hookEventName": hook.event(),
        "additionalContext": format!("{text}\n{FOOTER}"),
    }})
}
