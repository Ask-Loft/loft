//! The runs of an Assembly's declared checks in Claude Code's command hooks (the Feature "Record
//! an Assembly's checks"): before a shell call that no guard refuses, the run's start is recorded
//! where the command runs a check declared in the agent's working stage, and its key is kept in
//! `~/.yard/claude/runs/<session>/<call>`; after the call, its end. A call that succeeded exited
//! 0; one that failed gives its exit code in its error's first line, `Exit code N`. A failure
//! whose error gives none, as a time-out's, leaves the run with no end, and so does a call the
//! person cancels, which no hook hears: the run reads as interrupted once the session stops or the
//! Assembly is paused. A shell call of an Assembly that runs no declared check is posted as a
//! `shell` event that names only the programs it runs.

use std::fs;
use std::path::PathBuf;

use yardlog::Time;

use super::hook::Hook;
use super::store::{RUNS, Store};
use crate::yard::commands::assembly::run::{Shell, ended, run_key, started};
use crate::yard::page::post::to_running;
use crate::yard::session::event::shell_event;

/// Records the start of the run the shell call `hook` starts at `at`, where its command runs a
/// declared check, and keeps its key for the call's end; where it runs none in an Assembly, posts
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
        Shell::Run(run) => {
            if let Some(session) = path.parent() {
                let _ = fs::create_dir_all(session);
                let _ = fs::write(&path, run.key.to_string());
            }
        }
        Shell::Unchecked => {
            let dir = hook.dir().display().to_string();
            to_running(&shell_event(&agent, &dir, command, at));
        }
        Shell::Outside => {}
    }
}

/// Records the end of the run the shell call `hook` ends, where its start was recorded: with the
/// exit code 0 after `PostToolUse`, and with the one its error gives after `PostToolUseFailure`.
pub fn end(hook: &Hook) {
    let Some(path) = run_file(hook) else {
        return;
    };
    let kept = fs::read_to_string(&path).ok();
    let _ = fs::remove_file(&path);
    let Some(key) = kept.as_deref().and_then(run_key) else {
        return;
    };
    let exit = match hook.event() {
        "PostToolUse" => Some(0),
        _ => hook.field("error").and_then(exit_code),
    };
    if let Some(exit) = exit {
        let _ = ended(hook.dir(), &hook.agent(), key, exit);
    }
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

/// The file that keeps the key of the run the shell call of `hook` started.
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
