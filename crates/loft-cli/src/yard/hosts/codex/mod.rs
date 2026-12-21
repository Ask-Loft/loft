//! The Codex adapter: native hook input as a provider of the Yard translator, the native replies,
//! CLI JSON for Yard, usage accounting, and a Codex-owned background worker.

mod commands;
mod delivery;
mod hook;
mod notification_state;
mod observed;
mod reply;
mod state;
mod tasks;
mod usage;
mod watch;

pub(in crate::yard) use delivery::app_server;
pub use state::session_dir;
pub use usage::classify_event;

use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde_json::{Value, json};

use crate::finish::Finished;
use crate::json;
use crate::out::format::Output;
use crate::stop::Stop;
use crate::yard::failure::Failure;
use crate::yard::session::adapter_state::{STATE, held_in};
use crate::yard::session::guard::Judged;
use commands::Caller;
use delivery::notification_hooks::Disposition;
use hook::{Hook, HookKind};
use state::State;

use super::translator::{self, Prepared};

type Result<T> = std::result::Result<T, String>;

/// The host the adapter records its agents under.
pub const HOST: &str = "codex";

#[derive(Subcommand)]
pub enum Action {
    /// Read a native Codex hook from stdin and return its native response.
    Hook(Input),
    /// Run the session heartbeat and event delivery until Codex ends the hook or session.
    Watch(Input),
}

#[derive(Args)]
pub struct Input {
    /// The native hook object, or - for standard input.
    #[arg(long = "input", default_value = "-", value_name = "FILE")]
    source: PathBuf,
    /// The page server's port where no server runs yet.
    #[arg(long, default_value_t = crate::yard::args::DEFAULT_PORT)]
    port: u16,
    /// Observe an existing local app server at this absolute Unix-domain socket path.
    #[arg(long, value_name = "ABSOLUTE_PATH")]
    app_server_socket: Option<PathBuf>,
    #[command(flatten)]
    output: Output,
}

pub fn run(action: Action) -> Finished {
    let (input, watching, schema) = match action {
        Action::Hook(input) => (input, false, "loft-yard-codex-hook/2"),
        Action::Watch(input) => (input, true, "loft-yard-codex-watch/1"),
    };
    let result = delivery::app_server::endpoint(
        input.app_server_socket.as_deref(),
        std::env::var_os("CODEX_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
    .and_then(|socket| {
        crate::yard::input::json(&input.source)
            .map_err(Failure::message)
            .and_then(|native| answered(native, watching, input.port, socket.as_ref()))
    });
    match result {
        Ok(output) => {
            if input.output.json() {
                json::print(&json::result(
                    schema,
                    "handled",
                    json!({"hookOutput": output}),
                    vec![],
                ));
            } else {
                json::print(&output);
            }
            Finished::success("handled")
        }
        Err(message) => Stop::one("codex-hook", message).exit(schema, input.output.json()),
    }
}

/// The native answer to the hook object `native`, as the watch, where `watching`, or as the hook.
pub(super) fn answered(
    native: Value,
    watching: bool,
    port: u16,
    socket: Option<&PathBuf>,
) -> Result<Value> {
    serve(&Hook::read(native)?, watching, port, socket)
}

/// Serves `hook` as the watch, where `watching`, or as the hook. A working tree that does not use
/// Loft gets nothing: no context, no adapter state, no worker and no page server.
fn serve(hook: &Hook, watching: bool, port: u16, socket: Option<&PathBuf>) -> Result<Value> {
    let startup = (hook.kind() == HookKind::SessionStart
        && hook.0["source"] == "startup"
        && !hook.is_subagent())
    .then(crate::yard::serve::Startup::observe)
    .flatten();
    if !hook.scene().uses_loft() {
        if !watching {
            end_served(hook)?;
        }
        return Ok(json!({}));
    }
    if let Some(startup) = startup {
        let _ = startup.admit("codex", hook.session());
    }
    if hook.kind() == HookKind::PostModelRequest {
        // Diagnostic hooks must never consume the next user-facing warning.
        return state::Files::of_session(hook.session())?.update(|state| {
            usage::record(hook, state, true)?;
            Ok(json!({}))
        });
    }
    if watching {
        watch::run(hook, port, socket)
    } else {
        let mut output = handle(hook, port)?;
        if hook.kind() != HookKind::Other
            && output.get("systemMessage").is_none()
            && let Ok(files) = state::Files::of_session(hook.session())
            && let Ok(Some(message)) = files.update(|state| Ok(state.page_warning.take()))
        {
            output["systemMessage"] = json!(message);
        }
        Ok(output)
    }
}

/// Records the end of a session whose adapter state is kept, where its working tree no longer
/// uses Loft, so that the worker it started where it did stops; nothing for any other hook, or a
/// session that has no state.
fn end_served(hook: &Hook) -> Result<()> {
    if !matches!(
        hook.kind(),
        HookKind::SessionEnd | HookKind::SubagentStop | HookKind::Interrupt
    ) {
        return Ok(());
    }
    let Ok(files) = state::Files::of_session(hook.session()) else {
        return Ok(());
    };
    if !files.0.join(STATE).is_file() {
        return Ok(());
    }
    files.update(|state| {
        let caller = hook.caller(state);
        let (notified, main_turn) = reached(hook, caller.as_ref(), state);
        delivery::notification_hooks::record(hook, notified.as_ref(), &mut state.notifications);
        usage::record(hook, state, caller.is_some() || main_turn)?;
        if hook.kind() == HookKind::SessionEnd {
            state.stopped = true;
        }
        if let Some(observation) = observed::observation(hook) {
            state.activity.track(hook.scene(), &observation.moment);
        }
        Ok(())
    })
}

/// The events the state of `agent`'s session still holds, for a command's guards; none where the
/// state cannot be read.
pub fn pending(agent: &yardlog::Agent) -> (Vec<Value>, Vec<Value>) {
    session_dir(&agent.session).map_or_else(|_| (Vec::new(), Vec::new()), |dir| held_in(&dir))
}

/// What a hook came to under the session's lock.
struct Recorded {
    caller: Option<Caller>,
    disposition: Disposition,
    /// Whether the caller's work has ended, so that its plan mirrors no more tasks.
    ended: bool,
    judged: Option<Judged>,
    told: String,
}

fn handle(hook: &Hook, port: u16) -> Result<Value> {
    let Some(observation) = observed::observation(hook) else {
        return Ok(json!({}));
    };
    let files = state::Files::of_session(hook.session())?;
    let seen = files.peek(|state| state.activity)?;
    let held = || held_in(&files.0);
    let prepared = translator::prepare(&observation, &seen, &held);
    // Serializes hooks and task mirrors for this session; the worker never holds this lock
    // while posting, so an unavailable page cannot delay a native tool.
    let recorded = files.update(|state| record(hook, prepared, state))?;
    if recorded.disposition == Disposition::Canceled {
        return Ok(
            json!({"decision":"block","reason":"This Yard notification was canceled after native interruption or session end."}),
        );
    }
    // Yard Log takes the task changes under its own lock. A change Yard cannot take leaves the
    // hook answered as it would be without Yard: the native call already ran and its events are
    // kept.
    // Every end of an agent's work releases: an agent with no active assigned task writes nothing.
    if let Some(caller) = &recorded.caller {
        if releases(hook, Some(caller)) {
            let _ = tasks::task_writes::release(hook, caller, port);
        } else if !recorded.ended {
            let _ = tasks::mirror(hook, caller, port);
        }
    }
    if recorded.disposition != Disposition::Notification {
        usage::observer::readiness(&files, hook);
    }
    Ok(reply_to(hook, &recorded, port))
}

/// Records what `prepared` translates to in the session's `state`, with the hook's part in
/// notifications, usage and the life of the worker.
fn record(hook: &Hook, prepared: Prepared, state: &mut State) -> Result<Recorded> {
    let caller = prepared.agent(&state.activity).as_ref().map(Caller::of);
    let (notified, main_turn) = reached(hook, caller.as_ref(), state);
    let disposition =
        delivery::notification_hooks::record(hook, notified.as_ref(), &mut state.notifications);
    let mut recorded = Recorded {
        caller,
        disposition,
        ended: false,
        judged: None,
        told: String::new(),
    };
    if recorded.disposition == Disposition::Canceled {
        return Ok(recorded);
    }
    let translated = prepared
        .translate(&mut state.activity)
        .map_err(Failure::message)?;
    recorded.judged = translated.judged;
    recorded.told = translated.told;
    if translated.kept_going {
        // The turn goes on: its requests are still accounted for, and its agent keeps its tasks.
        state.keep(translated.events);
        recorded.caller = None;
        return Ok(recorded);
    }
    match hook.kind() {
        HookKind::SessionStart | HookKind::UserPromptSubmit => state.stopped = false,
        HookKind::SessionEnd => state.stopped = true,
        _ => {}
    }
    if let Some(key) = recorded.caller.as_ref().map(tasks::task_writes::actor_key) {
        if hook.kind().starts() {
            state.ended_tasks.remove(&key);
        } else if releases(hook, recorded.caller.as_ref()) {
            state.ended_tasks.insert(key.clone());
        }
        recorded.ended = state.ended_tasks.contains(&key);
    }
    usage::record(hook, state, recorded.caller.is_some() || main_turn)?;
    state.keep(translated.events);
    Ok(recorded)
}

/// Codex's native answer to `hook`: a guard's, or the context of a start or a prompt.
fn reply_to(hook: &Hook, recorded: &Recorded, port: u16) -> Value {
    let judged = recorded.judged.as_ref();
    if let Some(guarded) = judged.and_then(|judged| reply::guarded(hook, judged)) {
        return guarded;
    }
    let Some(caller) = &recorded.caller else {
        return json!({});
    };
    match hook.kind() {
        HookKind::SessionStart | HookKind::SubagentStart => {
            let briefing = translator::briefing(&caller.agent(), hook.dir(), port)
                .map_err(|failure| format!("Yard command failed: {}", failure.message()));
            reply::start(hook, caller, &briefing)
        }
        HookKind::UserPromptSubmit => reply::prompt(hook, caller, &recorded.told),
        _ => json!({}),
    }
}

/// Whom `hook`, recorded for `caller`, reaches in notifications, and whether it ends the main
/// agent's turn although its agent is uncertain, as it does where it names that turn.
fn reached(hook: &Hook, caller: Option<&Caller>, state: &State) -> (Option<Caller>, bool) {
    let main_turn = caller.is_none() && ends_main_turn(hook, state);
    let notified = caller.cloned().or_else(|| main_turn.then(|| main_of(hook)));
    (notified, main_turn)
}

/// Whether `hook`, which names no agent, ends the turn the main agent's thread runs: the turn it
/// names is the one the main agent's last prompt started, and no thread it names is another. A
/// subagent's turn runs in a thread of its own, with an id of its own. The prompt's turn outlasts
/// the accounting, which forgets a turn once the app server reports it over; only a session kept
/// before the notifications knew the turn goes by the accounting's.
fn ends_main_turn(hook: &Hook, state: &State) -> bool {
    let session = hook.session();
    let active = state.usage.active.get(session);
    let accounted = active.filter(|active| active.agent.is_none());
    let prompted = state.notifications.turn(session);
    let main = prompted.or_else(|| accounted.map(|active| active.turn.as_str()));
    !hook.is_subagent()
        && hook.kind().ends()
        && hook
            .0
            .get("thread_id")
            .is_none_or(|thread| thread == session)
        && main.is_some_and(|main| hook.0["turn_id"].as_str() == Some(main))
}

/// The main agent of `hook`'s session.
fn main_of(hook: &Hook) -> Caller {
    Caller {
        session: hook.session().to_owned(),
        agent: None,
    }
}

/// Whether `hook` ends the work of `caller`, a subagent where it names one.
fn releases(hook: &Hook, caller: Option<&Caller>) -> bool {
    hook.kind()
        .releases(caller.is_some_and(|caller| caller.agent.is_some()))
}

#[cfg(test)]
mod tests;
