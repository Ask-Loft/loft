//! The `yard` skill of Grok Build's two plugins: the shared workflow, the client's own way to its
//! caller, then what both clients share. The commands it gives are run as an agent runs them, so
//! that what the skill teaches is what `loft` takes.

use std::fs;
use std::process::Output;

use serde_json::Value;

use super::guide::{documented, goes_on, shell_blocks};
use super::native::Client;
use super::{TERMINAL, WINDOW, context, kept, open, readers, reply, shell, window};
use crate::common::skill::disclosure::{disclosed, names, read, single_spaced};
use crate::common::skill::markdown::{spans, table};
use crate::common::yard::{Yard, block, document};
use crate::common::{stderr, stdout};

const SOURCE: &str = "crates/loft-cli/skill/yard";

/// The `loft` under test.
const LOFT: &str = env!("CARGO_BIN_EXE_loft");

/// Each client with its plugin and its own adaptation.
const CLIENTS: [(Client, &str, &str); 2] = [
    (Client::Window, WINDOW_PLUGIN, "grok-build.md"),
    (Client::Terminal, TERMINAL_PLUGIN, "grok-build-tui.md"),
];
const WINDOW_PLUGIN: &str = "plugins/grok-build/loft";
const TERMINAL_PLUGIN: &str = "plugins/grok-build-tui/loft";

/// The operations a caller runs on Yard Log.
const OPERATIONS: [&str; 6] = ["read", "write", "wait", "withdraw", "close", "published"];

/// A plugin's `yard` skill with its references, each run of white space one space.
fn package(root: &str) -> String {
    disclosed(
        &format!("{root}/skills/yard/SKILL.md"),
        &format!("{root}/skills/yard/references"),
    )
}

/// The `loft yard` command the skill at `root` gives for `operation`, from its table.
fn command(root: &str, operation: &str) -> String {
    let skill = read(&format!("{root}/skills/yard/SKILL.md"));
    let start = format!("loft yard {operation} ");
    let rows = table(&skill, "Operation").rows;
    let mut commands = rows.iter().map(|row| spans(&row[1])[0]);
    let given = commands.find(|command| command.starts_with(&start));
    given
        .unwrap_or_else(|| panic!("{root} gives no `{operation}`"))
        .to_owned()
}

/// Asserts that the skill at `root`, with its references, says each of `phrases`.
fn says(root: &str, phrases: &[&str]) {
    let text = package(root);
    for phrase in phrases {
        assert!(text.contains(phrase), "{root} omits: {phrase}");
    }
}

/// Asserts that both clients' skills say each of `phrases` and none of `wrong`.
fn both_say(phrases: &[&str], wrong: &[&str]) {
    for (_, root, _) in CLIENTS {
        says(root, phrases);
        let text = package(root);
        for wrong in wrong {
            assert!(!text.contains(wrong), "{root} says: {wrong}");
        }
    }
}

#[test]
fn each_grok_build_yard_skill_is_the_shared_workflow_then_its_client_then_what_both_share() {
    let shared = read(&format!("{SOURCE}/SKILL.md"));
    let both = read(&format!("{SOURCE}/agents/grok.md"));
    for (_, root, own) in CLIENTS {
        let own = read(&format!("{SOURCE}/agents/{own}"));
        let skill = read(&format!("{root}/skills/yard/SKILL.md"));
        assert_eq!(skill, format!("{shared}\n{own}\n{both}"), "{root}");
        assert!(skill.lines().count() <= 500, "{root}");
        assert_eq!(
            names(&format!("{root}/skills/yard/references")),
            names(&format!("{SOURCE}/references")),
            "{root}"
        );
        let whole = package(root);
        for other in ["Claude", "Codex", "mcp__", "yard_write", "update_plan"] {
            assert!(!whole.contains(other), "{root} names {other}");
        }
    }
}

#[test]
fn each_grok_build_yard_skill_gives_its_client_s_caller_and_json_output_to_the_six_operations() {
    for (client, root, _) in CLIENTS {
        let host = client.host();
        let (session, other) = match client {
            Client::Window => ("--session=SESSION", TERMINAL),
            Client::Terminal => (r#"--session="${GROK_SESSION_ID:?}""#, WINDOW),
        };
        for operation in OPERATIONS {
            let given = command(root, operation);
            for part in [&format!("--host {host} "), session, "--format json"] {
                assert!(given.contains(part), "{given} lacks {part}");
            }
        }
        for (operation, part) in [
            ("read", "--mark-read"),
            ("write", "--based-on REVISION"),
            ("wait", "--heartbeat"),
            ("wait", "--submission KEY"),
        ] {
            let given = command(root, operation);
            assert!(given.contains(part), "{given} lacks {part}");
        }
        assert!(!package(root).contains(&format!("--host {other} ")));
    }
}

/// Runs `command`, one the skill gives, as `session`'s agent does: in a shell that names the
/// session where the client's shell does, and with the ids of its briefing where it does not.
fn follow(yard: &Yard, command: &str, session: &str, input: &str) -> Output {
    let file = yard.scratch.home().join("batch.json");
    fs::write(&file, input).unwrap();
    let line = command.replace("--session=SESSION", &format!("--session={session}"));
    let line = format!("{line} < '{}'", file.display());
    let named = command.contains("GROK_SESSION_ID").then_some(session);
    shell(yard, LOFT, &line, named)
}

/// The document of `operation`'s command of `root`, run by `session` with each of `values` in
/// place of its name.
fn said(yard: &Yard, root: &str, operation: &str, values: &[(&str, &str)], input: &str) -> Value {
    let mut given = command(root, operation);
    for (name, value) in values {
        given = given.replace(name, value);
    }
    let output = follow(yard, &given, "s2", input);
    assert!(output.status.success(), "{given}: {}", stderr(&output));
    document(operation, &output)
}

/// A stage of the agent's own, with a task and a question for the person.
const ASKS: &str = r#"[
    {"id": "work", "kind": "stage", "title": "Work", "status": "active"},
    {"id": "step", "kind": "task", "stage": "work", "title": "Step", "state": "open"},
    {"id": "which", "kind": "question", "stage": "work", "prompt": "Which?", "header": "Which",
     "options": [{"label": "One"}, {"label": "Two"}]}
]"#;

#[test]
fn the_commands_each_skill_gives_read_write_ask_wait_withdraw_and_close_as_the_client_s_caller() {
    for (client, root, _) in CLIENTS {
        let host = client.host();
        let yard = open();
        reply(&yard, &client.start(&yard, "s2"));
        let read = said(&yard, root, "read", &[], "");
        let revision = read["revision"].to_string();
        let own = format!("{host}~s2");
        assert_eq!(readers(&yard)[&own], read["revision"], "{host}");
        // The skill's write takes `--send` where it asks.
        let send = format!("{revision} --send");
        let wrote = said(&yard, root, "write", &[("REVISION", &send)], ASKS);
        let key = wrote["submission"].as_str().unwrap().to_owned();
        let waited = said(
            &yard,
            root,
            "wait",
            &[("KEY", &key), ("--timeout 540", "--timeout 0")],
            "",
        );
        assert_eq!(waited["outcome"], "pending", "{host}: {waited}");
        assert!(
            yard.home_file("sessions.json")[&own].is_string(),
            "{host}: the wait is a sign of life"
        );
        // A write on the revision it read before is refused, since its own write moved it on.
        let stale = command(root, "write").replace("REVISION", &revision);
        let output = follow(&yard, &stale, "s2", &ASKS.replace("Work", "Again"));
        assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
        said(&yard, root, "withdraw", &[("KEY", &key)], "");
        // The skill's `loft yard task` takes the caller's arguments and changes the state alone.
        assert!(package(root).contains("`loft yard task TASK-ID --state STATE`"));
        let caller = ["--host", host, "--session", "s2"];
        let task = [&["task", "step", "--state", "active"][..], &caller].concat();
        let output = yard.run(&task);
        assert!(output.status.success(), "{}", stderr(&output));
        let read = yard.read("s2", &["--host", host]);
        let step = &block(&read, "step")["version"]["body"];
        assert_eq!(step["state"], "active", "{host}");
        assert_eq!(step["title"], "Step", "{host}");
        assert_eq!(said(&yard, root, "close", &[], "")["outcome"], "closed");
    }
}

#[test]
fn the_agents_window_skill_takes_its_caller_from_the_briefing_alone_and_stops_without_one() {
    let yard = open();
    let told = context(&yard, &window(&yard, "s2"));
    // The skill quotes the line the hook gives, with the session's place marked.
    let line = told.lines().find(|line| line.starts_with("Yard caller:"));
    let line = line.unwrap().replace("s2", "SESSION");
    let quoted = line.split(". Use").next().unwrap();
    says(
        WINDOW_PLUGIN,
        &[
            &format!("`{quoted}`"),
            "Without that line, leave Yard alone: run no `loft yard` command",
            "never take a session id from another conversation, a file, the directory or the latest start",
            "start a new conversation",
            "Yard's guards are unavailable in this conversation",
            "Yard is unavailable",
        ],
    );
}

#[test]
fn the_terminal_ui_skill_gives_the_guide_s_two_commands_and_reads_only_where_the_first_says_so() {
    let guide = documented();
    let skill = read(&format!("{TERMINAL_PLUGIN}/skills/yard/SKILL.md"));
    let one_line = |line: &str| single_spaced(&line.replace('\\', ""));
    let given: Vec<String> = shell_blocks(&skill).into_iter().map(one_line).collect();
    assert_eq!(given, guide.each_ref().map(|line| one_line(line)));
    says(
        TERMINAL_PLUGIN,
        &[
            "Only if it succeeds and `workingTree.usesLoft` in its result is `true`",
            "Otherwise leave Yard alone",
            "Keep the `:?` in every command",
            "never use the id of another session",
        ],
    );
    // Run in a tree that does not use Loft, the first command stops the agent and leaves nothing.
    let yard = Yard::new();
    let before = kept(&yard);
    let [asks, _] = guide;
    let asked = shell(&yard, LOFT, &asks, Some("s2"));
    assert!(!goes_on(&asked));
    assert_eq!(kept(&yard), before);
}

#[test]
fn each_grok_build_yard_skill_is_for_the_main_agent_and_leaves_a_subagent_no_caller() {
    both_say(
        &[
            "Only the main agent keeps Yard Log",
            "a subagent or a background agent runs no `loft yard` command",
            "Keep the task yourself",
        ],
        &["--agent ", "--agent-type"],
    );
}

#[test]
fn each_grok_build_yard_skill_writes_on_the_revision_it_marked_as_read() {
    both_say(
        &[
            "Give `--based-on` the revision of your last read with `--mark-read`",
            "On a stale refusal, read again with `--mark-read` and rebuild the write",
        ],
        &[],
    );
}

#[test]
fn each_grok_build_yard_skill_sends_questions_and_plans_to_the_page_and_waits_again_while_pending()
{
    both_say(
        &[
            "Send questions, approvals and plans to the Yard page",
            "Do not ask through the client's own question dialog or plan mode",
            "A wait that ends `pending` has no answer yet",
            "run the same `loft yard wait --heartbeat` again",
            "Never take a `pending` result for an answer or an approval",
            "Do not end your turn while a decision you need is pending",
        ],
        &[],
    );
}

// What the hook itself declares of its sessions is held in `activity.rs`.
#[test]
fn no_grok_build_yard_skill_promises_notifications_mirrored_tasks_or_token_counts() {
    both_say(
        &[
            "Nothing tells you that the person has decided",
            "Your to-do list is not mirrored",
            "write each `task` block yourself",
            "Yard shows no token counts for your sessions",
        ],
        &[
            "When decision notifications are available",
            "mirrors successful",
            "end your turn after sending",
        ],
    );
}
