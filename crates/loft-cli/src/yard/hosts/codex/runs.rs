//! How a tool call ended in Codex's native hooks, from its `tool_response`: whether it failed, and
//! the exit code of a shell call, by which the translator ends the runs of the declared checks the
//! call made (the Feature "Record an Assembly's checks"). A response that gives no exit code
//! leaves those runs with no end.

use serde_json::Value;

use crate::yard::hosts::translator::{Code, Ended};

/// How a call ended that Codex answers with `response`, a `shell` call or another.
pub fn ended(response: &Value, shell: bool) -> Ended {
    let exit = Code::of(response).plain();
    Ended {
        denied: false,
        failed: exit
            .map(|code| code != 0)
            .or_else(|| response["isError"].as_bool()),
        shell,
        exit,
    }
}
