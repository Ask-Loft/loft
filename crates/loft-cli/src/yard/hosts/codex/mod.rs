//! The Codex adapter: native hook input, CLI JSON for Yard, and a Codex-owned background worker.

mod commands;
mod consulted;
mod context;
mod delivery;
mod guard;
mod notification_state;
mod state;
mod tasks;
mod translate;
mod usage;
mod watch;

pub(in crate::yard) use delivery::app_server;
pub use usage::classify_event;

use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde_json::{Value, json};

use crate::finish::Finished;
use crate::json;
use crate::out::format::Output;
use crate::stop::Stop;
use crate::yard::failure::Failure;
use crate::yard::session::codex_files::STATE;
use delivery::notification_hooks::Disposition;

type Result<T> = std::result::Result<T, String>;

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
            .map_err(message)
            .and_then(translate::Hook::read)
            .and_then(|hook| serve(&hook, watching, input.port, socket.as_ref()))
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

/// Serves `hook` as the watch, where `watching`, or as the hook. A working tree that does not use
/// Loft gets nothing: no context, no adapter state, no worker and no page server.
fn serve(
    hook: &translate::Hook,
    watching: bool,
    port: u16,
    socket: Option<&PathBuf>,
) -> Result<Value> {
    let startup = (hook.kind() == translate::HookKind::SessionStart
        && hook.0["source"] == "startup"
        && hook.0.get("agent_id").is_none())
    .then(crate::yard::serve::Startup::observe)
    .flatten();
    if crate::yard::session::uses_loft::of_agent(
        std::path::Path::new(hook.dir()),
        &hook.named_agent(),
    )
    .is_none()
    {
        if !watching {
            end_served(hook)?;
        }
        return Ok(json!({}));
    }
    if let Some(startup) = startup {
        let _ = startup.admit("codex", hook.session());
    }
    if hook.kind() == translate::HookKind::PostModelRequest {
        // Diagnostic hooks must never consume the next user-facing warning.
        return state::Files::of_session(hook.session())?.update(|state| {
            usage::record(hook, state)?;
            Ok(json!({}))
        });
    }
    if watching {
        watch::run(hook, port, socket)
    } else {
        let mut output = handle(hook, port)?;
        if hook.supported()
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
fn end_served(hook: &translate::Hook) -> Result<()> {
    if !matches!(
        hook.kind(),
        translate::HookKind::SessionEnd
            | translate::HookKind::SubagentStop
            | translate::HookKind::Interrupt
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
        delivery::notification_hooks::record(hook, caller.as_ref(), &mut state.notifications);
        usage::record(hook, state)?;
        if hook.kind() == translate::HookKind::SessionEnd {
            state.stopped = true;
            state.subagents.clear();
        } else if hook.kind() == translate::HookKind::SubagentStop {
            state.subagents.remove(hook.thread());
        }
        Ok(())
    })
}

pub(super) fn message(error: Failure) -> String {
    match error {
        Failure::Usage(message) => message,
        Failure::Stopped(stop) => stop.lines.join("; "),
        Failure::Refused { errors, .. } | Failure::Partial { errors, .. } => {
            json!(errors).to_string()
        }
    }
}

fn handle(hook: &translate::Hook, port: u16) -> Result<Value> {
    if !hook.supported() {
        return Ok(json!({}));
    }
    let files = state::Files::of_session(hook.session())?;
    let call = consulted::call(hook);
    let consulted = consulted::fields(call.as_ref());
    let spec = edited_spec(hook);
    // Serializes hooks and task mirrors for this session; the worker never holds this lock
    // while posting, so an unavailable page cannot delay a native tool.
    let agent = guard::agent(hook, &files);
    let (guarded, watched) = guard::judge(hook, agent.as_ref(), call.as_ref());
    let made = guard::made(hook, agent.as_ref(), &files);
    let mut told = Vec::new();
    let (caller, disposition, ended, guarded) = files.update(|state| {
        let caller = hook.caller(state);
        let disposition =
            delivery::notification_hooks::record(hook, caller.as_ref(), &mut state.notifications);
        if disposition == Disposition::Canceled {
            return Ok((caller, disposition, false, None));
        }
        // A refused Stop continues this turn. Record the guard once without
        // emitting turn.end or closing its request ledger.
        let mut guarded = guarded;
        if hook.kind() == translate::HookKind::Stop
            && guarded
                .as_ref()
                .is_some_and(|j| j.response() == yardlog::guards::Response::Refuse)
            && let Some(block) = guard::keep(guarded.take(), hook, agent.as_ref(), state)
        {
            return Ok((None, disposition, false, Some(block)));
        }
        let events = translate::events(hook, state, &consulted, spec)?;
        let key = caller.as_ref().map(tasks::task_writes::actor_key);
        if let Some(key) = &key {
            if hook.kind().starts() {
                state.ended_tasks.remove(key);
            } else if releases(hook, caller.as_ref()) {
                state.ended_tasks.insert(key.clone());
            }
        }
        usage::record(hook, state)?;
        state.keep(events);
        guard::watch(hook, state, watched);
        guard::keep_made(&made, hook, agent.as_ref(), state);
        let guarded = guard::keep(guarded, hook, agent.as_ref(), state);
        if hook.kind() == translate::HookKind::UserPromptSubmit {
            told = std::mem::take(&mut state.told);
        }
        let ended = key.is_some_and(|key| state.ended_tasks.contains(&key));
        Ok((caller, disposition, ended, guarded))
    })?;
    if disposition == Disposition::Canceled {
        return Ok(
            json!({"decision":"block","reason":"This Yard notification was canceled after native interruption or session end."}),
        );
    }
    // Yard Log takes the task changes under its own lock. A change Yard cannot take leaves the
    // hook answered as it would be without Yard: the native call already ran and its events are
    // kept.
    // Every end of an agent's work releases: an agent with no active assigned task writes nothing.
    if let Some(caller) = &caller {
        if releases(hook, Some(caller)) {
            let _ = tasks::task_writes::release(hook, caller, port);
        } else if !ended {
            let _ = tasks::mirror(hook, caller, port);
        }
    }
    if disposition != Disposition::Notification {
        usage::observer::readiness(&files, hook);
    }
    if let Some(reply) = guarded
        .as_ref()
        .and_then(|judged| guard::reply(hook, judged))
    {
        return Ok(reply);
    }
    let Some(caller) = caller else {
        return Ok(json!({}));
    };
    match hook.kind() {
        translate::HookKind::SessionStart | translate::HookKind::SubagentStart => {
            let briefing = commands::briefing(hook.dir(), &caller, port);
            Ok(context::start(hook, &caller, &briefing))
        }
        translate::HookKind::UserPromptSubmit => Ok(context::prompt(hook, &caller, &told)),
        _ => Ok(json!({})),
    }
}

/// Whether `hook` ends the work of `caller`, a subagent where it names one.
fn releases(hook: &translate::Hook, caller: Option<&commands::Caller>) -> bool {
    hook.kind()
        .releases(caller.is_some_and(|caller| caller.agent.is_some()))
}

fn edited_spec(hook: &translate::Hook) -> Option<bool> {
    // Asked of git before the session's lock is taken, as what a call consults is.
    (hook.kind() == translate::HookKind::PostToolUse)
        .then(|| {
            let agent = hook.agent();
            crate::yard::session::spec_state::changed(
                agent.as_ref(),
                std::path::Path::new(hook.dir()),
            )
        })
        .flatten()
        .map(|(_, changed)| changed)
}
