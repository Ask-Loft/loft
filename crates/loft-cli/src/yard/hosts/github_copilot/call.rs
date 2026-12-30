//! The tool call a hook of the Copilot runtime names: the command of a `Bash` call and the file an
//! `Edit` or a `Write` changes, as the hook's `tool_input` gives them, or the task a call has T3 Code
//! launch an agent with. What a hook leaves out, or gives
//! as something else, names nothing: a guard is given no command and no path that the runtime did not
//! give. The runtime calls a shell command that failed a success, so of a result only its kind and an
//! exit code in a field of its own are read, never its words.

use serde_json::Value;

use crate::yard::hosts::native::fields::{Fields, Result, one};
use crate::yard::hosts::native::report::{Call, Moved, input, tool};
use crate::yard::hosts::translator::{Code, Ended, Files, Launch, Work};

/// The runtime's kind of the result of a tool that did what it was called to.
const SUCCESS: &str = "success";

/// The call `hook` names, which an event `moved`, in a session that works in `dir`.
pub fn read<'a>(hook: &'a Fields, dir: &str, moved: Moved) -> Result<Call<'a>> {
    let tool = tool(hook)?;
    let input = input(hook)?;
    let launch = input.and_then(|input| Launch::read(tool.name(), input));
    let input = |name: &str| {
        let text = input?.get(name)?.as_str();
        text.filter(|text| !text.trim().is_empty())
    };
    let shell = tool.name() == Some("Bash");
    let work = match tool.name() {
        Some("Bash") => Work::shell(input("command"), None),
        Some("Edit" | "Write") => Work::Edit(Files {
            paths: input("path").map(str::to_owned).into_iter().collect(),
            from: dir.to_owned(),
        }),
        _ => Work::Other,
    };
    let result = one(
        hook,
        ["tool_result", "toolResult"],
        "the hook gives two results",
    )?;
    Ok(Call {
        tool,
        work,
        ended: ended(result, shell, moved),
        launch,
    })
}

/// How a call that `moved` ended, by its `result`: one of another kind than a success is a failure,
/// whatever event tells of it. A `shell` call whose result gives no clear exit code is said neither to
/// have failed nor not to.
fn ended(result: Option<&Value>, shell: bool, moved: Moved) -> Ended {
    let kind = result.and_then(|result| result.get("result_type"));
    let named = kind.and_then(Value::as_str);
    let fails = moved == Moved::Ran && named.is_some_and(|kind| kind != SUCCESS);
    let moved = if fails { Moved::Failed } else { moved };
    let code = match result {
        // A result of a kind that cannot be read is no result of this call's to go by.
        Some(_) if kind.is_some() && named.is_none() => Code::Unclear,
        Some(result) if shell => Code::of(result),
        _ => Code::Unsaid,
    };
    let failed = match (moved, code) {
        (Moved::Failed, _) => Some(true),
        (_, Code::Is(code)) => Some(code != 0),
        _ => (named.is_some() && !shell).then_some(false),
    };
    Ended {
        denied: named == Some("denied"),
        failed,
        shell,
        exit: moved.exit(code),
    }
}
