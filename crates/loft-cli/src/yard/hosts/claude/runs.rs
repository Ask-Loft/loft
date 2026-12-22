//! The exit code of a shell call in Claude Code's command hooks, by which the translator ends the
//! runs of the declared checks the call made (the Feature "Record an Assembly's checks"). Claude
//! Code gives no such code of its own: a call that failed names it in its error's first line, `Exit
//! code N`, and one that ran to its end with no error exited 0. It is known of no other call, whose
//! runs are left with no end: one whose error names none, as a time-out's; one the person cancels;
//! one that goes on in the background, whose hook tells only that it started; and one whose code
//! Claude Code takes for no error and tells by what it means alone, as the 1 of a `grep` that finds
//! nothing.

use serde_json::Value;

use crate::yard::hosts::translator::Code;

/// The exit code of the shell call whose end the hook object `hook` tells, where it is known: the
/// one its error gives where it `failed`, and 0 where its result is of a command that ended well.
pub fn exit(hook: &Value, failed: bool) -> Option<i64> {
    if failed {
        let error = hook["error"]
            .as_str()
            .filter(|_| hook["is_interrupt"] != true);
        return error.and_then(exit_code).filter(|code| *code != 0);
    }
    let result = hook["tool_response"].as_object()?;
    let is = |field: &str| result.get(field) == Some(&Value::Bool(true));
    let says = |field: &str| {
        let said = result.get(field).and_then(Value::as_str);
        said.is_some_and(|said| !said.is_empty())
    };
    let unknown = hook["tool_input"]["run_in_background"] == true
        || is("backgroundedByUser")
        || is("interrupted")
        || says("backgroundTaskId")
        || says("returnCodeInterpretation");
    // The Claude Code this was read against, 2.1.353, names no code beside these.
    match Code::of(&hook["tool_response"]) {
        Code::Unsaid => Some(0),
        code => code.plain(),
    }
    .filter(|_| !unknown)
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
