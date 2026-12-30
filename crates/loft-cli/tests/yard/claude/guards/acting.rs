//! The Claude Yard hook before a shell call whose `loft yard` command acts for an agent: denied
//! where that agent is not the one Claude Code says runs it, and the arguments that name it given.

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::common::yard::claude::{denied, guards, hook, running, served};

/// The subagent Claude Code names `a7b1` as it runs `command` in session `s1`.
fn as_worker(yard: &Yard, command: &str) -> Value {
    let mut start = running(yard, command);
    start["agent_id"] = json!("a7b1");
    start["agent_type"] = json!("builder");
    start
}

/// Why the hook denies `start`, where it does.
fn refusal(yard: &Yard, start: &Value) -> Option<String> {
    denied(&hook(yard, start, None)).map(ToOwned::to_owned)
}

#[test]
fn a_subagents_command_under_another_id_is_denied_with_the_arguments_that_name_it() {
    let (yard, _served) = served();
    for command in [
        "loft yard task t-1 --state done --session s1 --agent web-work --agent-type builder",
        "cd /tmp && /opt/bin/loft yard write --session=s1 --agent=web-work --agent-type=builder --input -",
        "for t in t-1 t-2; do loft yard task $t --state done --session s1 --agent web-work --agent-type builder; done",
        "loft yard task t-1 --state \"$STATE\" --session s1 --agent web-work --agent-type builder",
    ] {
        let reason = refusal(&yard, &as_worker(&yard, command)).expect(command);
        assert!(reason.contains("`web-work`"), "{reason}");
        assert!(
            reason.contains("`--agent a7b1 --agent-type builder`"),
            "{reason}"
        );
    }
}

#[test]
fn a_subagents_command_that_names_no_agent_is_denied_as_acting_for_the_main_agent() {
    let (yard, _served) = served();
    for command in [
        "loft yard task t-1 --state done --session s1",
        "loft yard assembly pause --session s1 --host claude-code",
        "loft yard write --session s1 --input \"$TMPDIR/blocks.json\" --send",
        "loft yard write --session s1 --input - --branch \"$BRANCH\"",
    ] {
        let reason = refusal(&yard, &as_worker(&yard, command)).expect(command);
        assert!(reason.contains("main agent"), "{reason}");
        assert!(
            reason.contains("`--agent a7b1 --agent-type builder`"),
            "{reason}"
        );
    }
}

#[test]
fn a_main_agents_command_that_names_a_subagent_is_denied_and_told_to_leave_the_agent_out() {
    let (yard, _served) = served();
    let command =
        "loft yard task t-1 --state active --session s1 --agent web-work --agent-type builder";
    let reason = refusal(&yard, &running(&yard, command)).expect("it is denied");
    assert!(
        reason.contains("leave `--agent` and `--agent-type` out"),
        "{reason}"
    );
    assert!(reason.contains("`web-work`"), "{reason}");
}

#[test]
fn a_command_is_judged_by_the_program_and_the_arguments_its_shell_variables_hold() {
    let (yard, _served) = served();
    let set = "L=\"/opt/loft/target/release/loft\"; A=\"--session s1 --agent web-work --agent-type builder --tree /work/web --port 7412\"";
    for command in [
        format!("{set}; $L yard task t-1 --state done ${{=A}}"),
        format!("{set}\n$L yard task t-1 --state done $A 2>&1 | tail -3"),
        "export ID=web-work\nloft yard task t-1 --session s1 --agent \"$ID\" --agent-type builder"
            .to_owned(),
        "ID=web-work; loft yard task t-1 --session=s1 --agent=${ID} --agent-type=builder"
            .to_owned(),
    ] {
        let reason = refusal(&yard, &as_worker(&yard, &command)).expect(&command);
        assert!(reason.contains("`web-work`"), "{reason}");
    }
    let own = "A='--session s1 --agent a7b1 --agent-type builder'; loft yard task t-1 ${=A}";
    assert_eq!(refusal(&yard, &as_worker(&yard, own)), None);
}

#[test]
fn a_command_of_its_own_agent_of_another_session_or_of_an_agent_left_untold_is_not_denied() {
    let (yard, _served) = served();
    for command in [
        "loft yard task t-1 --state done --session s1 --agent a7b1 --agent-type builder",
        "loft yard task t-1 --state done --session s2 --agent web-work --agent-type builder",
        "loft yard task t-1 --session s1 --host codex --agent web-work --agent-type builder",
        "loft yard task t-1 --state done --session s1 --agent \"$ID\" --agent-type builder",
        "loft yard task t-1 --state done --session s1 $WHO",
        "loft yard task t-1 --state done $WHO",
        "loft yard task t-1 --title \"pass --agent web-work\" --session s1 --agent a7b1 --agent-type builder",
        "loft yard read --session s1",
        "loft yard read --mark-read --session s1",
        "loft yard protocol --session s1",
        "echo loft yard task t-1 --session s1",
    ] {
        assert_eq!(
            refusal(&yard, &as_worker(&yard, command)),
            None,
            "{command}"
        );
    }
    assert_eq!(
        refusal(&yard, &running(&yard, "loft yard task t-1 --session s1")),
        None,
        "the main agent names no agent"
    );
}

#[test]
fn a_command_for_another_agent_is_denied_at_every_level_the_guards_act_at() {
    let (mut yard, _served) = served();
    let command = "loft yard task t-1 --session s1 --agent web-work --agent-type builder";
    for level in ["enforce", "warn", "record"] {
        yard.git = yard.git.clone().with_config("loft.guards", level);
        assert!(
            refusal(&yard, &as_worker(&yard, command)).is_some(),
            "{level}"
        );
    }
    assert!(guards(&yard).is_empty(), "it is no breach of a mode's rule");
}
