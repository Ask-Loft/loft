//! The exit code of a shell call in Claude Code's command hooks, by which the translator ends the
//! runs of the declared checks the call made (the Feature "Record an Assembly's checks"). A call
//! that succeeded exited 0; one that failed gives its exit code in its error's first line, `Exit
//! code N`. A failure whose error gives none, as a time-out's, leaves the runs with no end, and so
//! do a call the person cancels, which no hook hears, and one that goes on in the background, whose
//! hook tells only that it started.

use serde_json::Value;

/// The exit code of the shell call whose end the hook object `hook` tells: the one its error gives
/// where it `failed`, and 0 where it did not.
pub fn exit(hook: &Value, failed: bool) -> Option<i64> {
    if failed {
        hook["error"].as_str().and_then(exit_code)
    } else {
        (!in_background(hook)).then_some(0)
    }
}

/// Whether the shell call of `hook` goes on in the background, as the agent asked or as the
/// person sent it there, so that its end tells of its start alone.
fn in_background(hook: &Value) -> bool {
    hook["tool_input"]["run_in_background"] == true
        || hook["tool_response"]["backgroundTaskId"].is_string()
}

/// The exit code a failed shell call's error gives in its first line, `Exit code N`.
fn exit_code(error: &str) -> Option<i64> {
    let first = error.lines().next()?;
    first.trim().strip_prefix("Exit code ")?.trim().parse().ok()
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
