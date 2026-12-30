//! A paused Assembly holds its agents through the hooks: each tool call of an agent whose
//! working tree holds its Yard Log is denied, on Claude Code through the command hook and on
//! Codex through its native hook, with why it is paused and how it resumes, whatever level the
//! guards act at. The calls of Yard's tools that read Yard Log or resume the Assembly go through,
//! and so do the tools that read files, the shell commands that only read and the calls that act
//! only in another Assembly's worktree, judged there; a refusal changes no file, and once resumed
//! every call goes through again.

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::{denied, guards, hook, input, running};
use crate::common::yard::{Yard, document};
use crate::yard::assembly::{planned, specifying, started_with};
use crate::yard::codex;

/// A `PreToolUse` of session `s1`'s main agent that calls `tool` with `tool_input`.
fn calling(yard: &Yard, tool: &str, tool_input: Value) -> Value {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!(tool);
    start["tool_input"] = tool_input;
    start
}

/// The calls a pause holds: an edit, a shell command, a web fetch and a write of Yard Log.
fn held(yard: &Yard) -> Vec<Value> {
    let readme = yard.scratch.0.join("README.md").display().to_string();
    vec![
        calling(yard, "Edit", json!({"file_path": readme})),
        calling(yard, "Bash", json!({"command": "cargo test"})),
        calling(yard, "WebFetch", json!({"url": "https://example.com"})),
        calling(yard, "mcp__loft__yard_write", json!({"batch": []})),
    ]
}

/// The calls a pause lets through: Yard's read and the resume, as tools and as commands.
fn let_through(yard: &Yard) -> Vec<Value> {
    vec![
        calling(yard, "mcp__loft__yard_read", json!({})),
        calling(
            yard,
            "mcp__loft__yard_assembly",
            json!({"action": "resume"}),
        ),
        calling(
            yard,
            "Bash",
            json!({"command": "loft yard read --session s1"}),
        ),
        calling(
            yard,
            "Bash",
            json!({"command": "loft yard assembly resume --session s1"}),
        ),
    ]
}

/// An Assembly at Intent the person paused with `reason`, its page server running, in a
/// repository whose guards only record.
fn paused(reason: &str) -> (Yard, Served) {
    let mut yard = started_with(Yard::new());
    yard.git = yard.git.clone().with_config("loft.guards", "record");
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let output = yard.run(&["assembly", "pause", "--session", "s1", "--reason", reason]);
    assert_eq!(document("assembly-pause", &output)["outcome"], "paused");
    (yard, served)
}

#[test]
fn each_tool_call_of_a_paused_assembly_s_agent_is_denied_on_claude_code_saying_why_and_how_it_resumes()
 {
    let (yard, _served) = paused("Lunch first.");
    let before = snapshot(&yard.scratch.0);
    for call in held(&yard) {
        let document = hook(&yard, &call, None);
        let reason = denied(&document).unwrap_or_else(|| panic!("not denied: {call}"));
        assert!(reason.contains("`assembly-paused`"), "{reason}");
        assert!(reason.contains("Lunch first."), "{reason}");
        assert!(reason.contains("loft yard assembly resume"), "{reason}");
    }
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a refusal changed a file"
    );
    let refused: Vec<(String, String)> = guards(&yard);
    assert_eq!(refused.len(), 4, "{refused:?}");
    assert!(
        refused
            .iter()
            .all(|(rule, response)| rule == "assembly-paused" && response == "refused"),
        "{refused:?}"
    );
}

#[test]
fn a_paused_assembly_lets_through_the_calls_that_read_yard_log_or_resume_it() {
    let (yard, _served) = paused("Lunch first.");
    for call in let_through(&yard) {
        let document = hook(&yard, &call, None);
        assert_eq!(denied(&document), None, "{call}: {document}");
    }
    let pausing = calling(
        &yard,
        "mcp__loft__yard_assembly",
        json!({"action": "pause"}),
    );
    assert!(denied(&hook(&yard, &pausing, None)).is_some());
}

/// Shell commands made only of commands that read.
const READS: [&str; 9] = [
    "git log --oneline -5",
    "git status --short",
    "git diff HEAD~1 -- README.md",
    "git show HEAD:README.md",
    "ls -la",
    "cat README.md",
    "git -C . log | head -3 && pwd",
    "cd spec && ls 2>/dev/null",
    "grep -rn shelf . 2>&1 | wc -l",
];

/// Shell commands that hold a command that does not only read, write to a file through a
/// redirection, or that the guards cannot read in full.
const UNREAD: [&str; 10] = [
    "ls && cargo test",
    "git log > log.txt",
    "echo done>notes.txt",
    "cat \"$(ls)\"",
    "cat `ls`",
    "find . -name '*.tmp' -delete",
    "git branch -D old",
    "git -c core.pager=less log",
    "GIT_PAGER=less git log",
    "./ls",
];

/// The Codex hook's start of a `Bash` call of `command` as `c-1`.
fn codex_running(yard: &Yard, command: &str) -> Value {
    let mut start = codex::event(yard, "PreToolUse");
    start["tool_name"] = json!("Bash");
    start["tool_use_id"] = json!("c-1");
    start["tool_input"] = json!({ "command": command });
    start
}

#[test]
fn a_paused_assembly_lets_through_the_tools_that_read_files_and_the_shell_commands_that_only_read()
{
    let (yard, _served) = paused("Lunch first.");
    let readme = yard.scratch.0.join("README.md").display().to_string();
    let mut calls = vec![
        calling(&yard, "Read", json!({ "file_path": readme })),
        calling(&yard, "Grep", json!({"pattern": "shelf", "path": "."})),
        calling(&yard, "Glob", json!({"pattern": "**/*.rs"})),
    ];
    calls.extend(READS.iter().map(|command| running(&yard, command)));
    for call in &calls {
        let document = hook(&yard, call, None);
        assert_eq!(denied(&document), None, "{call}: {document}");
    }
    for command in ["git log --oneline", "ls -la"] {
        let output = codex::hook(&yard, &codex_running(&yard, command));
        assert_eq!(denied(&output), None, "{command}: {output}");
    }
    assert_eq!(guards(&yard), Vec::new());
}

#[test]
fn a_paused_assembly_denies_a_shell_command_that_does_more_than_read_or_that_it_cannot_read_in_full()
 {
    let (yard, _served) = paused("Lunch first.");
    let before = snapshot(&yard.scratch.0);
    for command in UNREAD {
        let document = hook(&yard, &running(&yard, command), None);
        let reason = denied(&document).unwrap_or_else(|| panic!("not denied: {command}"));
        assert!(reason.contains("`assembly-paused`"), "{command}: {reason}");
    }
    let output = codex::hook(&yard, &codex_running(&yard, "ls > files.txt"));
    let reason = denied(&output).expect("the call is denied");
    assert!(reason.contains("`assembly-paused`"), "{reason}");
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a refusal changed a file"
    );
}

#[test]
fn a_call_that_acts_only_in_another_assembly_s_worktree_is_judged_there_and_not_held_by_the_pause()
{
    let (yard, _served) = paused("Lunch first.");
    let other = started_with(Yard::new());
    let tree = other
        .scratch
        .0
        .canonicalize()
        .unwrap()
        .display()
        .to_string();
    let own = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let there = [
        calling(
            &yard,
            "Edit",
            json!({ "file_path": format!("{tree}/README.md") }),
        ),
        running(&yard, &format!("cd {tree} && cargo test")),
        running(&yard, &format!("git -C {tree} add README.md")),
    ];
    for call in &there {
        let document = hook(&yard, call, None);
        assert_eq!(denied(&document), None, "{call}: {document}");
    }
    // A call that acts where the agent works as well is held by its pause.
    for command in [
        format!("cargo test && cd {tree} && cargo test"),
        format!("cd {tree} && cp README.md {own}/README.md"),
        format!("cd {tree} && cargo test > {own}/out.txt"),
    ] {
        let reason = denied(&hook(&yard, &running(&yard, &command), None)).map(str::to_owned);
        assert!(
            (reason.as_deref()).is_some_and(|reason| reason.contains("Lunch first.")),
            "{command}: {reason:?}"
        );
    }
    // There, the rules of that worktree's Assembly hold it, such as its own pause.
    let pause = [
        "assembly",
        "pause",
        "--session",
        "s1",
        "--reason",
        "Theirs.",
    ];
    assert_eq!(
        document("assembly-pause", &other.run(&pause))["outcome"],
        "paused"
    );
    for call in &there {
        let reason = denied(&hook(&yard, call, None)).map(str::to_owned);
        assert!(
            (reason.as_deref()).is_some_and(|reason| reason.contains("Theirs.")),
            "{call}: {reason:?}"
        );
    }
}

#[test]
fn once_resumed_the_agent_s_tool_calls_go_through_again() {
    let (yard, _served) = paused("Lunch first.");
    let output = yard.run(&["assembly", "resume", "--session", "s1"]);
    assert_eq!(document("assembly-resume", &output)["outcome"], "resumed");
    for call in held(&yard) {
        let document = hook(&yard, &call, None);
        assert_eq!(denied(&document), None, "{call}: {document}");
    }
}

#[test]
fn an_agent_whose_working_tree_holds_another_yard_log_is_not_held_by_the_pause() {
    let (_paused, _served) = paused("Lunch first.");
    let other = Yard::new();
    let stage = json!([{"id": "s", "kind": "stage", "title": "S", "status": "active"}]);
    other.write("s1", &stage.to_string(), &[]);
    for call in held(&other) {
        let document = hook(&other, &call, None);
        assert_eq!(denied(&document), None, "{call}: {document}");
    }
}

/// A commit of another branch, which a merge or a cherry-pick stopped in the tree brings in.
const OTHER: &str = "f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0";

#[test]
fn a_commit_that_concludes_a_stopped_merge_or_cherry_pick_is_denied_while_the_assembly_is_paused() {
    // At Specify, a merge stopped; at Build, a cherry-pick stopped with `spec/` clean, its
    // resolution staged in the same call.
    let cases = [
        (specifying(Yard::with_spec()), "git commit --no-edit", true),
        (
            planned(Yard::with_spec()),
            "git add -A && git commit --no-edit",
            false,
        ),
    ];
    let mut let_through = Vec::new();
    for (mut yard, command, merge) in cases {
        let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
        let output = yard.run(&["assembly", "pause", "--session", "s1", "--reason", "Wait."]);
        assert_eq!(document("assembly-pause", &output)["outcome"], "paused");
        let unstopped = denied(&hook(&yard, &running(&yard, command), None)).map(str::to_owned);
        assert!(
            (unstopped.as_deref()).is_some_and(|reason| reason.contains("`assembly-paused`")),
            "with nothing stopped: {command}: {unstopped:?}"
        );
        yard.git = if merge {
            yard.git.clone().merging(OTHER)
        } else {
            yard.git.clone().picking(OTHER)
        };
        let reason = denied(&hook(&yard, &running(&yard, command), None)).map(str::to_owned);
        if !(reason.as_deref()).is_some_and(|reason| reason.contains("`assembly-paused`")) {
            let_through.push((command, merge, reason));
        }
    }
    assert!(
        let_through.is_empty(),
        "the commit that concludes the stop goes through the pause: {let_through:?}"
    );
}

#[test]
fn a_codex_agent_s_tool_call_on_a_paused_assembly_is_denied_through_its_native_hook() {
    let (yard, _served) = paused("Lunch first.");
    let mut start = codex::event(&yard, "PreToolUse");
    start["tool_name"] = json!("Bash");
    start["tool_use_id"] = json!("c-1");
    start["tool_input"] = json!({"command": "cargo test"});
    let output = codex::hook(&yard, &start);
    let reason = denied(&output).expect("the call is denied");
    assert!(reason.contains("`assembly-paused`"), "{reason}");
    start["tool_input"] = json!({"command": "loft yard read --host codex"});
    assert_eq!(denied(&codex::hook(&yard, &start)), None);
}
