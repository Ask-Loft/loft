//! The `yard` skill of Grok Build's two plugins: the shared workflow, the client's own way to its
//! caller, then what both clients share. The commands it gives are run as an agent runs them, so
//! that what the skill teaches is what `loft` takes.

use std::fs;
use std::process::{Child, Output, Stdio};

use serde_json::{Value, json};

use super::guide::{documented, goes_on, shell_blocks};
use super::native::{Client, merged};
use super::{TERMINAL, WINDOW, agent_shell, context, kept, open, readers, reply, shell, window};
use crate::common::skill::disclosure::{disclosed, names, read, single_spaced};
use crate::common::skill::markdown::{spans, table};
use crate::common::yard::grok_build::{TERMINAL_PLUGIN, WINDOW_PLUGIN};
use crate::common::yard::{Yard, block, document, holder, until_leased};
use crate::common::{stderr, stdout};
use crate::yard::agents::on_request::on_request;

const SOURCE: &str = "crates/loft-cli/skill/yard";

/// The `loft` under test.
const LOFT: &str = env!("CARGO_BIN_EXE_loft");

/// Each client with its plugin and its own adaptation.
const CLIENTS: [(Client, &str, &str); 2] = [
    (Client::Window, WINDOW_PLUGIN, "grok-build.md"),
    (Client::Terminal, TERMINAL_PLUGIN, "grok-build-tui.md"),
];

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

/// The command by which the skill at `root` takes up a task.
fn takes_up(root: &str) -> String {
    let skill = read(&format!("{root}/skills/yard/SKILL.md"));
    let blocks = shell_blocks(&skill);
    let given = blocks.into_iter().find(|block| block.contains("assignee"));
    given
        .unwrap_or_else(|| panic!("{root} shows no task taken up"))
        .to_owned()
}

#[test]
fn a_task_taken_up_as_each_skill_shows_is_the_caller_s_own_and_returns_to_open_when_interrupted() {
    // What a shell would run or cut short, were it to read the title.
    const TITLE: &str = "It's `touch ran` $(touch ran) & 100% $HOME";
    for (client, root, _) in CLIENTS {
        let host = client.host();
        let yard = open();
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let wrote = said(&yard, root, "write", &[("REVISION", "1")], ASKS);
        let revision = wrote["revision"].to_string();
        let given = takes_up(root);
        let values = [
            ("--session=SESSION", "--session=s2"),
            (r#""session": "SESSION""#, r#""session": "s2""#),
            ("REVISION", &revision),
            ("TASK-ID", "step"),
            ("STAGE-ID", "work"),
            ("TITLE", TITLE),
        ];
        let line = values.iter().fold(given, |line, (name, value)| {
            assert!(line.contains(name) || name.contains("SESSION"), "{name}");
            line.replace(name, value)
        });
        let named = (client == Client::Terminal).then_some("s2");
        if named.is_some() {
            let before = kept(&yard);
            assert!(!shell(&yard, LOFT, &line, None).status.success());
            assert_eq!(kept(&yard), before, "a shell that names no session");
        }
        let output = shell(&yard, LOFT, &line, named);
        assert!(output.status.success(), "{line}: {}", stderr(&output));
        let step = || {
            let read = yard.read("s2", &["--host", host]);
            block(&read, "step")["version"]["body"].clone()
        };
        let own = json!({"host": host, "session": "s2"});
        assert_eq!(step()["assignee"], own, "{host}");
        assert_eq!(step()["title"], TITLE, "{host}");
        assert_eq!(step()["state"], "active", "{host}");
        assert!(!yard.scratch.0.join("ran").exists(), "{host}");
        reply(&yard, &client.interrupted(&yard, "s2", "turn-one"));
        assert_eq!(step()["state"], "open", "{host}: the interruption");
        assert_eq!(step()["assignee"], own, "{host}");
    }
    both_say(
        &[
            "with your own host and session as its `assignee`",
            "Neither `loft yard task` nor a write without an `assignee` assigns it",
        ],
        &[],
    );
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
            // Loading the skill by hand makes no caller, and no key of Yard Log stands in for one.
            "even where this skill was loaded by hand",
            "don't look for a substitute",
            "open no file under `.yard/` or `~/.yard/` to find an id",
            "The key of a stage, a task, a submission or Yard Log is no session",
            "If it says `no recorded start`, stop using Yard",
            "Yard's guards are unavailable in this conversation",
            "Yard is unavailable",
        ],
    );
}

#[test]
fn the_agents_window_skill_has_the_person_check_the_start_hook_before_a_new_conversation() {
    let text = package(WINDOW_PLUGIN);
    let place = |said: &str| text.find(said).unwrap_or_else(|| panic!("omits: {said}"));
    let hook = place("`sessionStart` ran and succeeded in the client's Execution Log");
    let anew = place("Then open a new local conversation in the Agents Window");
    assert!(hook < anew, "the hook is checked first");
    says(
        WINDOW_PLUGIN,
        &[
            "Leave installing or changing hooks to the person",
            "The editor's sidebar can leave the start out",
            "Use Yard only if a briefing with that line reaches this conversation after all",
        ],
    );
}

#[test]
fn the_terminal_ui_skill_gives_the_guide_s_two_commands_and_reads_only_where_the_first_says_so() {
    let guide = documented();
    let skill = read(&format!("{TERMINAL_PLUGIN}/skills/yard/SKILL.md"));
    let one_line = |line: &str| single_spaced(&line.replace('\\', ""));
    let given: Vec<String> = shell_blocks(&skill).into_iter().map(one_line).collect();
    // The write of a task follows them.
    assert_eq!(given[..2], guide.each_ref().map(|line| one_line(line)));
    assert_eq!(given.len(), 3, "{given:?}");
    says(
        TERMINAL_PLUGIN,
        &[
            "Only if it succeeds, `workingTree.usesLoft` in its result is `true` and \
             `workingTree.onRequest` is absent",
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

#[test]
fn each_grok_build_yard_skill_checks_the_wait_it_has_in_the_background_before_it_starts_another() {
    both_say(
        &[
            "give the shell tool a `block_until_ms` above the wait's `--timeout`",
            "A wait moved to the background still runs and still holds the submission",
            "check it until it ends, and take its result",
            "make sure that it has exited",
            "Never run two waits on one submission",
            "Where its result is lost, read Yard Log: its `submissions` are those still open",
        ],
        &[],
    );
    let terminal = [
        "`get_command_or_subagent_output`",
        "`kill_command_or_subagent`",
    ];
    says(TERMINAL_PLUGIN, &terminal);
    for tool in terminal {
        assert!(!package(WINDOW_PLUGIN).contains(tool), "{tool}");
    }
    says(
        WINDOW_PLUGIN,
        &["an output file", "`exit_code` once it has exited"],
    );
}

/// Starts `wait`, a wait of session `s2` on the submission `key` by a skill's command, and gives it
/// once it holds the submission and `again`, the same wait for no time, was refused beside it. The
/// second runs only once the first has the lease: before, it could take the lease itself and have
/// the first refused.
fn in_the_background(yard: &Yard, key: &str, wait: &str, again: &str) -> Child {
    assert!(!holder(yard, key).exists(), "an earlier wait left its mark");
    let line = wait.replace("--session=SESSION", "--session=s2");
    let mut shell = agent_shell(yard, LOFT, &format!("exec {line}"), Some("s2"));
    let mut running = shell.stdout(Stdio::null()).spawn().unwrap();
    until_leased(yard, key);
    let refused = document("wait", &follow(yard, again, "s2", ""));
    assert_eq!(refused["errors"][0]["kind"], "leased", "{refused}");
    assert!(running.try_wait().unwrap().is_none(), "the first stopped");
    running
}

#[test]
fn a_second_wait_beside_one_in_the_background_is_refused_until_the_first_has_ended() {
    for (client, root, _) in CLIENTS {
        let yard = open();
        reply(&yard, &client.start(&yard, "s2"));
        let send = [("REVISION", "1 --send")];
        let wrote = said(&yard, root, "write", &send, ASKS);
        let key = wrote["submission"].as_str().unwrap();
        let wait = command(root, "wait").replace("KEY", key);
        let again = wait.replace("--timeout 540", "--timeout 0");
        // Stopped and seen to exit, it lets another go on.
        let mut first = in_the_background(&yard, key, &wait, &again);
        first.kill().unwrap();
        first.wait().unwrap();
        let pending = follow(&yard, &again, "s2", "");
        assert_eq!(document("wait", &pending)["outcome"], "pending");
        // One whose result is lost is no longer among those open, and a wait gives it again.
        let mut first = in_the_background(&yard, key, &wait, &again);
        said(&yard, root, "withdraw", &[("KEY", key)], "");
        assert!(first.wait().unwrap().success(), "{client:?}");
        let read = said(&yard, root, "read", &[], "");
        assert_eq!(read["submissions"], json!([]), "{client:?}");
        let decided = follow(&yard, &wait, "s2", "");
        assert_eq!(document("wait", &decided)["outcome"], "withdrawn");
    }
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

#[test]
fn each_grok_build_yard_skill_tells_how_the_person_asks_where_yard_client_waits() {
    both_say(
        &[
            "Yard Client waits",
            "keep no Yard Log",
            "Your loading this skill asks for nothing",
            "a prompt whose first line is exactly `Use Yard`",
            "While the person has the Assembly you work in paused, every tool call is denied",
        ],
        &["/loft:yard", "$loft:yard"],
    );
    says(
        WINDOW_PLUGIN,
        &["The Agents Window reports none for a command that fails, so that run has no end"],
    );
    // The read the skill gives for it is the briefing of the caller the start named.
    let yard = on_request(open());
    let client = Client::Window;
    let told = context(&yard, &client.start(&yard, "s2"));
    assert!(told.contains("Yard caller: --host grok-build --session=s2"));
    let asking = json!({ "prompt": "Use Yard" });
    reply(
        &yard,
        &merged(client.prompt(&yard, "s2", "turn-one"), &asking),
    );
    let skill = read(&format!("{WINDOW_PLUGIN}/skills/yard/SKILL.md"));
    let reads = shell_blocks(&skill)[0].replace("SESSION", "s2");
    let read = document("read", &follow(&yard, &reads, "s2", ""));
    let text = read["context"]["text"].as_str().unwrap();
    assert!(text.contains("Yard Log is open"), "{text}");
}
