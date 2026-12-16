//! The runs of an Assembly's declared checks in Claude Code's command hooks (the Feature "Record
//! an Assembly's checks"): before a shell call that no guard refuses, the start of a run is
//! recorded of each check declared in the agent's working stage that the command runs, and the
//! runs' keys are kept in `~/.yard/claude/runs/<session>/<call>`, one on each line; after the
//! call, their end. A call that succeeded exited 0; one that failed gives its exit code in its
//! error's first line, `Exit code N`. A failure whose error gives none, as a time-out's, leaves
//! the runs with no end, and so do a call the person cancels, which no hook hears, and one that
//! goes on in the background, whose hook tells only that it started: the runs read as interrupted
//! once the session stops or the Assembly is paused. A shell call of an Assembly that runs no
//! declared check is posted as a `shell` event that names only the programs it runs.

use std::fs;
use std::path::PathBuf;

use yardlog::Time;

use super::hook::Hook;
use super::store::{RUNS, Store};
use crate::yard::commands::assembly::run::{Shell, ended, run_key, started};
use crate::yard::page::post::to_running;
use crate::yard::session::event::shell_event;

/// Records the start of the runs the shell call `hook` makes at `at` of the declared checks its
/// command runs, and keeps their keys for the call's end; where it runs none in an Assembly, posts
/// the programs it runs, and nothing else of it.
pub fn start(hook: &Hook, at: Time) {
    let Some(command) = hook.raw()["tool_input"]["command"].as_str() else {
        return;
    };
    let Some(path) = run_file(hook) else {
        return;
    };
    let agent = hook.agent();
    match started(hook.dir(), &agent, command) {
        Shell::Runs(started) => {
            if let Some(session) = path.parent() {
                let keys: Vec<String> = (started.runs.iter())
                    .map(|(key, _)| key.to_string())
                    .collect();
                let _ = fs::create_dir_all(session);
                let _ = fs::write(&path, keys.join("\n"));
            }
        }
        Shell::Unchecked => {
            let dir = hook.dir().display().to_string();
            to_running(&shell_event(&agent, &dir, command, at));
        }
        Shell::Outside => {}
    }
}

/// Records the end of the runs the shell call `hook` ends, where their start was recorded: with
/// the exit code 0 after `PostToolUse`, and with the one its error gives after
/// `PostToolUseFailure`.
pub fn end(hook: &Hook) {
    let Some(path) = run_file(hook) else {
        return;
    };
    let kept = fs::read_to_string(&path).unwrap_or_default();
    let _ = fs::remove_file(&path);
    let keys: Vec<_> = kept.lines().filter_map(run_key).collect();
    let exit = match hook.event() {
        "PostToolUse" => (!in_background(hook)).then_some(0),
        _ => hook.field("error").and_then(exit_code),
    };
    if let Some(exit) = exit {
        ended(hook.dir(), &hook.agent(), &keys, exit);
    }
}

/// Whether the shell call of `hook` goes on in the background, as the agent asked or as the
/// person sent it there, so that its end tells of its start alone.
fn in_background(hook: &Hook) -> bool {
    let raw = hook.raw();
    raw["tool_input"]["run_in_background"] == true
        || raw["tool_response"]["backgroundTaskId"].is_string()
}

/// Forgets the runs kept for the session's calls as it ends.
pub fn forget(hook: &Hook) {
    if let Some(store) = Store::of_home() {
        store.forget_session(RUNS, hook.session());
    }
}

/// The exit code a failed shell call's error gives in its first line, `Exit code N`.
fn exit_code(error: &str) -> Option<i64> {
    let first = error.lines().next()?;
    first.trim().strip_prefix("Exit code ")?.trim().parse().ok()
}

/// The file that keeps the keys of the runs the shell call of `hook` started.
fn run_file(hook: &Hook) -> Option<PathBuf> {
    if hook.field("tool_name")? != "Bash" {
        return None;
    }
    let call = hook.field("tool_use_id")?;
    Some(Store::of_home()?.call_file(RUNS, hook.session(), call))
}

#[cfg(test)]
mod tests {
    use super::exit_code;

    #[test]
    fn the_exit_code_is_read_from_the_first_line_of_the_error_alone() {
        assert_eq!(exit_code("Exit code 101\nerror: test failed"), Some(101));
        assert_eq!(exit_code("Exit code -1"), Some(-1));
        assert_eq!(
            exit_code("Command timed out after 2m 0s\nExit code 1"),
            None
        );
        assert_eq!(exit_code(""), None);
    }
}
