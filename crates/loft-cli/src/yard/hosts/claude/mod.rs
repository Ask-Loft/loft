//! `loft yard claude hook` (the Claude Yard hook Feature): reads one hook object of Claude
//! Code's and answers it as Claude Code reads a command hook's output. The Loft plugin's command
//! hooks run it where Claude Code's built-in guard passes over a user's mod's hooks, and
//! everywhere else alike, so that it alone serves what the mod cannot hear there: the context as
//! a session or a subagent starts, the continuation of a session after `/clear` or a resume, the
//! guards, the main agent's plan mode, whether `spec/` holds a change, compactions and the page's
//! decision of a plan. Each hook goes through the Yard translator, as every provider's does
//! (`command`).
//! A hook it does not serve, or one it cannot serve because Yard Log or the page server cannot be
//! reached, it answers with nothing, so that Claude Code goes on as it would without the plugin;
//! so it answers every hook whose working tree does not use Loft, writing nothing (`uses_loft`).
//! A session in which Yard Client waits to be asked is answered by `waiting` until it asks.
//!
//! With `--observations` it relays a batch of the Loft mod's observations through the translator
//! instead (`observations`), with `--post` an earlier mod's own request, and with `--registered`
//! it records that the mod registered Yard's tools in a session (`tools`).

mod acting;
mod command;
mod handoff;
mod hook;
mod legacy;
mod notices;
mod observations;
mod plan;
mod provider;
mod runs;
mod session;
mod store;
mod tools;
mod waiting;

use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use serde_json::{Value, json};

use crate::finish::Finished;
use crate::json;
use crate::out::format::Output;
use crate::stop::Stop;
use crate::yard::failure::Failure;
use crate::yard::hosts::hook_replies;
use crate::yard::page::post::{self, to_running};
use hook::Hook;
pub use tools::{Seen, seen};

const SCHEMA: &str = "loft-yard-claude-hook/5";

/// Why a relay did not post what it was given.
const UNPOSTED: &str = "The verified Yard server did not accept the post.";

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
    /// Translate a batch of the Loft mod's observations and relay the events they come to.
    #[arg(long, hide = true, conflicts_with = "post")]
    observations: bool,
    /// Record that the Loft mod registered Yard's tools in a session, as the input
    /// `{session, tools}` names them.
    #[arg(long, hide = true, conflicts_with_all = ["post", "observations"])]
    registered: bool,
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
    if input.observations {
        return match observations::relay(&input.source) {
            Ok(()) => finished(&input, "posted", Some(&json!({}))),
            Err(refused) => refused.stop().exit(SCHEMA, input.output.json()),
        };
    }
    if input.registered {
        return match register(&input.source) {
            Ok(()) => finished(&input, "recorded", None),
            Err(message) => Stop::one("claude-hook", message).exit(SCHEMA, input.output.json()),
        };
    }
    let answered = crate::yard::input::json(&input.source)
        .map_err(Failure::message)
        .and_then(Hook::read)
        .map(|hook| {
            let answered = command::answer(&hook, input.host_pid, input.port);
            if !answered.events.is_empty() {
                to_running(&Value::Array(answered.events));
            }
            answered.reply
        });
    match answered {
        // Claude Code reads no output at all as nothing to say.
        Ok(output) if !input.output.json() && output == json!({}) => Finished::success("handled"),
        Ok(output) => hook_replies::handled(SCHEMA, &output, input.output.json()),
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
            let bytes = post::answer(&home, path, &body, limit)?;
            serde_json::from_slice::<Value>(&bytes).ok()
        });
    let Some(answer) = output else {
        return Stop::one("claude-hook", UNPOSTED.to_owned()).exit(SCHEMA, input.output.json());
    };
    let answer = if path == "/api/events" {
        json!({})
    } else {
        answer
    };
    finished(input, "posted", Some(&answer))
}

/// Records that the mod registered Yard's tools in a session now, as the object `{session, tools}`
/// in the file `source` names them, unless a registration of that session is kept already.
fn register(source: &Path) -> Result<(), String> {
    let at = crate::yard::now().map_err(Failure::message)?;
    let given = crate::yard::input::json(source).map_err(Failure::message)?;
    let registered = tools::Registered::read(&given, at)?;
    let store = store::Store::of_home().ok_or("no Yard home is known")?;
    let path = store.of_session(store::ACTIVITY, registered.session());
    store.change(&path, |kept: &mut session::Session| {
        kept.register(registered);
    })
}

/// What a relay finished with once the page server took what it relayed, with `answer`, the
/// part of the page server's answer the mod reads, or a record once it is kept, as `outcome`.
fn finished(input: &Input, outcome: &'static str, answer: Option<&Value>) -> Finished {
    if input.output.json() {
        let fields = answer.map_or_else(|| json!({}), |answer| json!({ "answer": answer }));
        json::print(&json::result(SCHEMA, outcome, fields, Vec::new()));
    }
    Finished::success(outcome)
}

/// The edits under `spec/` of `agent`'s session that the command hooks heard, for a command's
/// guards: the mod's events of them may still be to come.
pub fn pending(agent: &yardlog::Agent) -> (Vec<Value>, Vec<Value>) {
    let edits = store::Store::of_home().map_or_else(Vec::new, |store| {
        let path = store.of_session(store::ACTIVITY, &agent.session);
        store::Store::peek_at::<session::Session>(&path).held()
    });
    (Vec::new(), edits)
}

/// Claude Code's answer to the hook object `raw` and the events it posts, for the conformance
/// scenarios, which deliver the events themselves.
#[cfg(test)]
pub(in crate::yard) fn answered(raw: Value, port: u16) -> Result<(Value, Vec<Value>), String> {
    let hook = Hook::read(raw)?;
    let answered = command::answer(&hook, None, port);
    Ok((answered.reply, answered.events))
}

/// The events the batch `value` of the mod's observations comes to, for the conformance
/// scenarios, which deliver the events themselves.
#[cfg(test)]
pub(in crate::yard) fn observed(value: Value) -> Result<Vec<Value>, String> {
    let translated = observations::translated(value);
    let placed = translated.map_err(|refused| refused.stop().lines.join("; "))?;
    Ok(placed.into_iter().map(|(_, event)| event).collect())
}
