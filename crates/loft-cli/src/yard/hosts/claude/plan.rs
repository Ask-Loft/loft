//! The page's decision of a plan. When the agent presents a plan with `ExitPlanMode`, the Loft
//! mod sends it to Yard Log before Claude Code asks the person, and Claude Code runs the
//! `PermissionRequest` hook beside its own dialog. The hook waits on the newest open submission
//! of the hook's agent that holds a plan-mode `plan` block, for as long as the person takes, and
//! answers Claude Code where the page decided it: an approval ends plan mode and the agent goes
//! on in auto mode, a rejection gives the agent the person's reason. A decision made in the
//! terminal first ends the wait, and the hook answers nothing. The hook takes no lease on the
//! submission: where the host ends `ExitPlanMode` itself, the agent waits on the plan with
//! `yard_wait`, and the hook, which still runs, must not refuse that wait.
//!
//! Such a host leaves the session in plan mode after the person approves the plan on the page, so
//! Claude Code goes on asking for each call that plan mode holds back. The first call of the main
//! agent that asks after the approval carries it to Claude Code: the hook allows it and moves the
//! session to auto mode.

use serde_json::{Value, json};
use yardlog::actor::identity;
use yardlog::modes::Input;
use yardlog::query::{self, State};
use yardlog::record::body::Body;
use yardlog::{BlockKey, YardLog};
use yardlog_store::home::Home;

use super::hook::Hook;
use crate::out::format::{Format, Output};
use crate::yard::args::{Beyond, WaitArgs, Writer};
use crate::yard::branch::{Branch, log_of};
use crate::yard::caller::{Caller, Continuations};
use crate::yard::commands::wait::{LONGEST, watch};
use crate::yard::session::{modes, totals};
use crate::yard::working_tree::{Follows, target};

/// Claude Code's answer to the `PermissionRequest` hook: for `ExitPlanMode`, the page's decision,
/// or nothing where there is no plan to wait on or the terminal decided it; for any other tool,
/// the approval of the main agent's plan that the session's plan mode outlived, where there is one.
pub fn decide(hook: &Hook, port: u16) -> Value {
    if hook.field("tool_name") != Some("ExitPlanMode") {
        return carried(hook);
    }
    let Some(submission) = newest(hook, port) else {
        return json!({});
    };
    loop {
        match watch(hook.dir(), wait_args(hook, &submission, port)) {
            Ok(("pending", _)) => {}
            Ok((_, fields)) => return answer(hook, &fields),
            Err(_) => return json!({}),
        }
    }
}

/// The key of the newest open submission the hook's agent sent that holds a plan-mode plan.
fn newest(hook: &Hook, port: u16) -> Option<String> {
    let caller = Caller::new(&hook.runner());
    let dir = target(hook.dir(), None, caller.agent.as_ref(), Follows::Work).ok()?;
    let branch = Branch::locate(&dir, Beyond { port }).ok()?;
    let held = branch.store.read().ok()?;
    let log = log_of(&held)?;
    let home = Home::from_env();
    let continuations = Continuations::read(home.as_ref()).ok()?;
    let mine = continuations.identity(caller.agent());
    log.root
        .submissions
        .iter()
        .filter(|submission| query::state_of(log, submission) == State::Open)
        .filter(|submission| {
            query::sender(submission)
                .agent()
                .is_some_and(|sender| continuations.identity(sender) == mine)
        })
        .filter(|submission| submission.blocks.iter().any(|key| in_plan_mode(log, *key)))
        .max_by_key(|submission| {
            let sent = query::sending(submission);
            (sent.at, sent.revision)
        })
        .map(|submission| submission.key.to_string())
}

fn wait_args(hook: &Hook, submission: &str, port: u16) -> WaitArgs {
    let runner = hook.runner();
    WaitArgs {
        submission: submission.to_owned(),
        timeout: LONGEST,
        heartbeat: false,
        writer: Writer {
            host: runner.host,
            session: hook.session().to_owned(),
            agent: runner.agent,
            agent_type: runner.agent_type,
            tree: None,
        },
        beyond: Beyond { port }.into(),
        output: Output {
            format: Some(Format::Json),
        },
    }
}

/// Claude Code's answer from what the wait gave: the plan's outcome, where the page gave it.
fn answer(hook: &Hook, fields: &Value) -> Value {
    let Some(outcome) = fields["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|block| block["kind"] == "plan")
        .map(|block| &block["outcome"])
        .filter(|outcome| outcome["channel"] == "page")
    else {
        return json!({});
    };
    let decision = if outcome["verdict"] == "approved" {
        let input = &hook.raw()["tool_input"];
        let mut kept = serde_json::Map::new();
        for field in ["plan", "planFilePath"] {
            if let Some(text) = input[field].as_str() {
                kept.insert(field.to_owned(), json!(text));
            }
        }
        json!({
            "behavior": "allow",
            "updatedInput": kept,
            "updatedPermissions": [to_auto()],
        })
    } else {
        json!({"behavior": "deny", "message": rejection(outcome["reason"].as_str())})
    };
    json!({"hookSpecificOutput": {"hookEventName": hook.event(), "decision": decision}})
}

/// The change of the session's mode to auto mode that an approval brings.
fn to_auto() -> Value {
    json!({"type": "setMode", "mode": "auto", "destination": "session"})
}

/// Claude Code's answer to a call of the session's main agent that asks in plan mode after the
/// person approved the agent's plan: allowed, with the session moved to auto mode. Nothing for a
/// subagent's call, a call asked in another mode, or one asked while no approval stands.
fn carried(hook: &Hook) -> Value {
    if hook.is_subagent() || hook.field("permission_mode") != Some("plan") || !approved(hook) {
        return json!({});
    }
    json!({"hookSpecificOutput": {"hookEventName": hook.event(), "decision": {
        "behavior": "allow",
        "updatedPermissions": [to_auto()],
    }}})
}

/// Whether the person approved the main agent's plan after the agent last entered or left plan
/// mode or sent a plan, as the session's event log gives them.
fn approved(hook: &Hook) -> bool {
    let Some(home) = Home::from_env() else {
        return false;
    };
    let main = hook.agent();
    let mut approved = false;
    let key = identity::session_key(&main.host, &main.session);
    totals::replay(&home, &key, |logged| {
        if logged.event.agent() != main {
            return;
        }
        match modes::input(&logged.event) {
            Some(Input::PlanApproved) => approved = true,
            Some(Input::HostPlan(_) | Input::PlanSent) => approved = false,
            _ => {}
        }
    });
    approved
}

/// What the agent is told of a rejection on the page, as the Loft mod words it.
fn rejection(reason: Option<&str>) -> String {
    match reason.filter(|reason| !reason.is_empty()) {
        Some(reason) => format!("The person rejected the plan on the Yard page: {reason}"),
        None => "The person rejected the plan on the Yard page.".to_owned(),
    }
}

/// Whether `block` is a plan presented in plan mode.
fn in_plan_mode(log: &YardLog, block: BlockKey) -> bool {
    log.block(block).is_some_and(
        |(_, block)| matches!(&block.current().body, Body::Plan(plan) if plan.plan_mode),
    )
}
