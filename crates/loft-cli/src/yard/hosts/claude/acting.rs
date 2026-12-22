//! A shell call of Claude Code's whose `loft yard` command writes to Yard Log as another agent of
//! the session than the one that runs it. Claude Code gives a subagent its id only as it starts,
//! so an id that a main agent puts in a subagent's brief names no one: Yard Log would keep it as
//! the writer of the subagent's tasks, and count the subagent's requests toward none of them. The
//! hook is told which agent runs the call, so it refuses the command and gives the arguments that
//! name that agent, however strictly the repository has the guards act.

use super::hook::Hook;
use crate::yard::session::consult::{acts_for, commands_of};

/// Why the shell call `hook` starts is refused, where a `loft yard` command of it acts for another
/// agent of the hook's session than the one that runs it.
pub fn refusal(hook: &Hook) -> Option<String> {
    if hook.field("tool_name")? != "Bash" {
        return None;
    }
    let command = hook.raw()["tool_input"]["command"].as_str()?;
    let runner = hook.runner();
    let other = acts_for(&commands_of(command)).into_iter().find(|named| {
        named.session == hook.session()
            && named.host.as_ref().is_none_or(|host| *host == runner.host)
            && named.agent != runner.agent
    })?;
    let whom = match &other.agent {
        Some(id) => format!("the agent `{id}`"),
        None => "the session's main agent".to_owned(),
    };
    let remedy = match (&runner.agent, &runner.agent_type) {
        (Some(id), Some(kind)) => format!(
            "Run it again with `--agent {id} --agent-type {}`, which name you as Claude Code does: Yard Log counts your tokens toward a task by that id.",
            argument(kind)
        ),
        _ => "The session's main agent runs it, so leave `--agent` and `--agent-type` out. Claude Code gives a subagent its id only as it starts, so put no id in a subagent's brief.".to_owned(),
    };
    Some(format!(
        "`loft yard {}` would act for {whom}, which is not the agent that runs it. {remedy}",
        other.command
    ))
}

/// `value` as one argument of a shell command: between single quotes where it holds anything but
/// letters, digits and the marks a shell takes as they stand.
fn argument(value: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/');
    if !value.is_empty() && value.chars().all(plain) {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::argument;

    #[test]
    fn an_agent_type_with_a_space_or_a_quote_is_given_as_one_argument() {
        assert_eq!(argument("plugin:builder"), "plugin:builder");
        assert_eq!(argument("Company Researcher"), "'Company Researcher'");
        assert_eq!(argument("Ada's"), r"'Ada'\''s'");
    }
}
