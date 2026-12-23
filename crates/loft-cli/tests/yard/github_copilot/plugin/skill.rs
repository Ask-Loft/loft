//! The `yard` skill of the Copilot plugin: the shared workflow, then what is Copilot's own. The
//! commands it gives are run as Copilot's agent runs them, in a shell that names its session, so that
//! what the skill teaches is what `loft` takes.

use std::fs;
use std::process::Output;

use serde_json::{Value, json};

use super::super::native::{CLIENTS, all};
use super::super::{HOST, SHELL_SESSION, context, open, start};
use super::DESKTOP_VERSION;
use crate::common::skill::disclosure::{names, read};
use crate::common::skill::operations::{
    self, ASKS, OPERATIONS, command, command_with, package, takes_up,
};
use crate::common::stderr;
use crate::common::yard::github_copilot::{NOTICE, PLUGIN};
use crate::common::yard::{Yard, block, document};
use crate::yard::agents::on_request::on_request;
use crate::yard::grok_build::readers;

const SOURCE: &str = "crates/loft-cli/skill/yard";

/// Asserts that the skill says each of `phrases` and none of `wrong`.
fn says(phrases: &[&str], wrong: &[&str]) {
    operations::says(PLUGIN, phrases);
    let text = package(PLUGIN);
    for wrong in wrong {
        assert!(!text.contains(wrong), "the skill says: {wrong}");
    }
}

/// Runs `line`, which the skill gives, as the agent of session `s2` does: in a shell that names it.
fn agent(yard: &Yard, line: &str) -> Output {
    let line = line.replace("SESSION", "s2");
    let mut shell = yard.agent_shell(env!("CARGO_BIN_EXE_loft"), &line);
    shell.env(SHELL_SESSION, "s2").output().unwrap()
}

/// Runs `line` as [`agent`] does, with `input` on its standard input.
fn follow(yard: &Yard, line: &str, input: &str) -> Output {
    let file = yard.scratch.home().join("batch.json");
    fs::write(&file, input).unwrap();
    agent(yard, &format!("{line} < '{}'", file.display()))
}

/// The document of the skill's command for `operation`, with each of `values` in place of its name.
fn said(yard: &Yard, operation: &str, values: &[(&str, &str)], input: &str) -> Value {
    let given = command_with(PLUGIN, operation, values);
    let output = follow(yard, &given, input);
    assert!(output.status.success(), "{given}: {}", stderr(&output));
    document(operation, &output)
}

#[test]
fn the_copilot_yard_skill_is_the_shared_workflow_then_its_own_and_names_no_other_host() {
    let shared = read(&format!("{SOURCE}/SKILL.md"));
    let own = read(&format!("{SOURCE}/agents/github-copilot.md"));
    let revisions = read(&format!("{SOURCE}/agents/revisions.md"));
    let skill = read(&format!("{PLUGIN}/skills/yard/SKILL.md"));
    assert_eq!(skill, format!("{shared}\n{own}\n{revisions}"));
    assert!(skill.lines().count() <= 500);
    assert_eq!(
        names(&format!("{PLUGIN}/skills/yard/references")),
        names(&format!("{SOURCE}/references"))
    );
    says(
        &[
            "They run in local sessions of the Copilot CLI and of the Copilot harness in Visual \
             Studio Code, but do nothing on Windows",
            &format!(
                "In the GitHub Copilot app they were seen to run only in {DESKTOP_VERSION} for macOS, in \
                 the current checkout of a trusted project"
            ),
            "assume that none runs until this session has its briefing",
        ],
        &["Claude", "Codex", "Grok", "mcp__", "yard_write", "$loft:"],
    );
}

#[test]
fn the_copilot_yard_skill_s_commands_read_write_ask_wait_withdraw_and_close_as_its_caller() {
    for operation in OPERATIONS {
        let given = command(PLUGIN, operation);
        let caller = format!("loft yard {operation} --host {HOST} --session=SESSION ");
        assert!(given.starts_with(&caller), "{given}");
        assert!(given.ends_with(" --format json"), "{given}");
    }
    let yard = open();
    context(&yard, &start(&yard, "s2"));
    let own = format!("{HOST}~s2");
    let read = said(&yard, "read", &[], "");
    assert_eq!(readers(&yard)[&own], read["revision"]);
    // The skill's write takes `--send` where it asks.
    let send = format!("{} --send", read["revision"]);
    let wrote = said(&yard, "write", &[("REVISION", &send)], ASKS);
    let key = wrote["submission"].as_str().unwrap();
    for _ in 0..2 {
        let values = [("KEY", key), ("--timeout 540", "--timeout 0")];
        let waited = said(&yard, "wait", &values, "");
        assert_eq!(waited["outcome"], "pending", "{waited}");
    }
    assert!(command(PLUGIN, "wait").contains(" --heartbeat "));
    assert!(yard.home_file("sessions.json")[&own].is_string());
    // A write on the revision it read before is refused, since its own write moved it on.
    let stale = command(PLUGIN, "write").replace("REVISION", &read["revision"].to_string());
    let refused = follow(&yard, &stale, &ASKS.replace("Work", "Again"));
    assert_eq!(refused.status.code(), Some(1));
    said(&yard, "withdraw", &[("KEY", key)], "");
    assert_eq!(said(&yard, "close", &[], "")["outcome"], "closed");
}

#[test]
fn the_copilot_skill_takes_its_caller_from_the_briefing_s_line_alone_and_stops_without_it() {
    let yard = open();
    let told = context(&yard, &start(&yard, "s2"));
    // The skill quotes the line the hook gives, with the session's place marked.
    let line = told.lines().find(|line| line.starts_with("Yard caller:"));
    let line = line.unwrap().replace("s2", "SESSION");
    let quoted = line.split(". Use").next().unwrap();
    says(
        &[
            &format!("`{quoted}`"),
            "Give exactly those arguments to every operation below",
            "Without that line you have no caller: run no `loft yard` command",
            "even where this skill was loaded by hand",
            "Never take a session id from another conversation, a file, the directory or the latest \
             start",
            "The key of a stage, a task, a submission or Yard Log is no session",
            "`loft` refuses another `github-copilot` caller than your own session",
            "a refusal that says the caller is not this shell's session is no reason to try another",
            "Without `--host` a command acts for a session of another host, and nothing refuses it",
        ],
        &["refuses any caller but your own session"],
    );
}

#[test]
fn the_copilot_skill_leaves_a_subagent_no_caller_and_has_the_main_agent_keep_its_task() {
    says(
        &[
            "Only the main agent keeps Yard Log",
            "a subagent runs no `loft yard` command and never acts under your caller",
            "Keep the task yourself",
            "tell it to run no `loft yard` command",
            "no edit under `spec/` and no commit, which no guard would judge",
        ],
        &["--agent ", "--agent-type"],
    );
}

#[test]
fn the_copilot_skill_tells_how_the_person_asks_and_the_words_it_gives_bring_the_briefing() {
    says(
        &[
            "Yard Client waits",
            "keep no Yard Log",
            "Your loading this skill asks for nothing",
            "a prompt whose first line is exactly `Use Yard`",
            "for this session alone",
        ],
        &[],
    );
    let yard = on_request(open());
    let told = context(&yard, &start(&yard, "s2"));
    assert!(!told.contains("Yard caller:"), "{told}");
    let told = context(&yard, &CLIENTS[0].prompt(&yard, "s2", 1, "Use Yard"));
    assert!(told.contains("Yard Log is open"), "{told}");
    assert!(told.contains("Yard caller: --host github-copilot --session=s2"));
}

#[test]
fn the_copilot_skill_recovers_a_missing_start_by_the_person_s_own_steps_in_their_order() {
    let text = package(PLUGIN);
    let place = |said: &str| text.find(said).unwrap_or_else(|| panic!("omits: {said}"));
    let steps = [
        "`loft` plugin is enabled and that the folder is trusted",
        "Send a prompt whose first line is exactly `Use Yard`",
        "Where that brings no briefing, resume the session",
        "Then start a new local session",
    ]
    .map(place);
    assert!(steps.is_sorted(), "{steps:?}");
    says(
        &[
            "Leave installing, enabling and trusting to the person",
            "\"Yard is unavailable.\" means that the briefing failed",
            "`loft yard doctor`",
            "A start that says the plugin found no `loft` that serves GitHub Copilot",
            "the hooks judge and record nothing",
        ],
        &[],
    );
    assert!(NOTICE.contains("the Loft plugin found no `loft` that serves GitHub Copilot"));
    // A session whose start no hook told of is briefed by the second step.
    let yard = open();
    let told = context(&yard, &CLIENTS[1].prompt(&yard, "s2", 1, "Use Yard"));
    assert!(told.contains("Yard caller:"), "{told}");
}

#[test]
fn the_copilot_skill_verifies_the_page_before_it_sends_the_person_there_to_decide() {
    says(
        &[
            "Before you send the person to the page for a decision, run `loft yard page` in the \
             intended worktree",
            "give them the address it verified, never one from memory",
            "run `loft yard start` only when the person asks",
        ],
        &[],
    );
}

#[test]
fn a_task_the_copilot_skill_takes_up_is_its_own_and_returns_to_open_as_the_session_ends() {
    // What a shell would run or cut short, were it to read the title.
    const TITLE: &str = "It's `touch ran` $(touch ran) & 100% $HOME";
    says(
        &[
            "with your own host and session as its `assignee`",
            "Neither `loft yard task` nor a write without an `assignee` assigns it",
            "Your to-do list is not mirrored, so write each `task` block yourself",
            "`active` before its work starts, `done` as its work ends",
        ],
        &["mirrors successful"],
    );
    for client in CLIENTS {
        let yard = open();
        context(&yard, &client.start(&yard, "s2"));
        let wrote = said(&yard, "write", &[("REVISION", "1")], ASKS);
        let revision = wrote["revision"].to_string();
        let given = takes_up(PLUGIN);
        let line = [
            ("REVISION", revision.as_str()),
            ("TASK-ID", "step"),
            ("STAGE-ID", "work"),
            ("TITLE", TITLE),
        ]
        .iter()
        .fold(given, |line, (name, value)| {
            assert!(line.contains(name), "{name}");
            line.replace(name, value)
        });
        let output = agent(&yard, &line);
        assert!(output.status.success(), "{line}: {}", stderr(&output));
        let step = || {
            let read = yard.read("s2", &["--host", HOST]);
            block(&read, "step")["version"]["body"].clone()
        };
        let own = json!({"host": HOST, "session": "s2"});
        assert_eq!(step()["assignee"], own);
        assert_eq!(step()["title"], TITLE);
        assert_eq!(step()["state"], "active");
        assert!(!yard.scratch.0.join("ran").exists());
        all(&yard, &[client.session_end(&yard, "s2")]);
        assert_eq!(step()["state"], "open", "{client:?}");
        assert_eq!(step()["assignee"], own, "{client:?}");
    }
}

#[test]
fn the_copilot_skill_sends_a_whole_plan_and_builds_nothing_until_it_is_approved() {
    says(
        &[
            "Send questions, approvals and plans to the Yard page with `--send`",
            "one complete `plan` block, with its steps, its tests and what it assumes",
            "edit no code until the plan is approved",
            "A rejected plan you revise whole, with the person's reason, and send in a new submission",
        ],
        &[],
    );
}

#[test]
fn the_copilot_skill_waits_again_on_the_same_submission_and_takes_pending_for_no_answer() {
    says(
        &[
            "A wait that ends `pending` has no answer yet",
            "run the same `loft yard wait --heartbeat` again, on the same submission",
            "Never take a `pending` result for an answer or an approval",
            "never write the person's answer yourself",
            "Do not end your turn while a decision you need is pending",
            "`initial_wait` above the wait's `--timeout`",
            "Never run two waits on one submission",
            "Nothing tells you that the person has decided",
        ],
        &[
            "When decision notifications are available",
            "end your turn after sending",
        ],
    );
}

#[test]
fn the_copilot_skill_keeps_yard_s_decisions_apart_from_copilot_s_modes_and_permissions() {
    says(
        &[
            "Do not ask through Copilot's own question dialog or plan mode: neither reaches Yard Log",
            "Approval on the page neither changes Copilot's mode nor grants a permission",
            "a permission Copilot grants approves nothing in Yard Log",
        ],
        &[],
    );
}

#[test]
fn the_copilot_skill_states_what_the_guards_miss_and_that_a_check_s_run_gets_no_result() {
    says(
        &[
            "A guard's refusal denies the call with its reason",
            "a hook that runs out of time leaves the call to Copilot's own permissions",
            "A subagent's calls are not judged",
            "No refusal is no proof that a call was judged",
            "Copilot reports a shell command that failed as a success and gives no exit code",
            "shows as running and then as interrupted, never as passed or failed",
            "Say in your task what the check gave",
            "a gate needs passed has to be run by an agent of another host",
            "Yard counts your tokens only where your client keeps each request's counts on this machine",
            "the tested Copilot CLI does and the tested harness in Visual Studio Code doesn't",
            "Where the page shows none they are unknown, not zero",
        ],
        &[],
    );
}
