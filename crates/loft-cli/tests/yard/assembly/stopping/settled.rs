//! The end of a declared check's run, wherever the agent, the branch or `loft` itself is by then: it
//! goes to the Yard Log that holds the run's start, by the agent that started it, once that Yard
//! Log can be written. What an earlier `loft` kept of a run under way is carried on.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use software_plant::Clock;
use yardlog::{Actor, YardLog};

use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::{hook as claude_hook, input};
use crate::common::yard::{ASK, EPOCH_TEXT, Yard, document, on_head};
use crate::yard::assembly::CHECK;
use crate::yard::assembly::checks::{building, ran, runs, shell_call};
use crate::yard::codex;

/// The branch whose Yard Log holds the Assembly.
const BRANCH: &str = "feature";

/// A key of a run that no Yard Log holds.
const NO_RUN: &str = "01a2fc00-0000-7000-8000-000000000001";

/// An Assembly at Build, whose sessions are heard now.
fn checking() -> Yard {
    let yard = building();
    yard.heard(&[("s1", EPOCH_TEXT), ("codex~codex-session", EPOCH_TEXT)]);
    yard
}

/// [`checking`], whose stage `build`, active for the Codex session, declares [`CHECK`] and
/// `cargo clippy`.
fn checking_for_codex() -> Yard {
    let yard = checking();
    let stage = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                        "checks": [CHECK, "cargo clippy"]}]);
    let args = ["write", "--session", "codex-session", "--host", "codex"];
    let written = document("write", &yard.run_with(&args, &stage.to_string()));
    assert_eq!(written["outcome"], "written", "{written}");
    yard
}

/// The Codex hook `event` of the shell call `call` that runs `command`.
fn codex_call(yard: &Yard, event: &str, call: &str, command: &str) -> Value {
    let mut hooked = codex::event(yard, event);
    hooked["tool_name"] = json!("Bash");
    hooked["tool_use_id"] = json!(call);
    hooked["tool_input"] = json!({"command": command});
    if event == "PostToolUse" {
        hooked["tool_response"] = json!({"exit_code": 0});
    }
    hooked
}

/// How each run of the stage `build` stands.
fn states(yard: &Yard) -> Vec<Value> {
    let runs = runs(yard);
    runs.iter().map(|run| run["state"].clone()).collect()
}

/// Who made the last Act of the Yard Log in `folder`.
fn last_actor(folder: &Path) -> Actor {
    let read = |name: &str| fs::read(folder.join(name)).ok();
    let log = YardLog::read(&read("yardlog.yaml").unwrap(), read).unwrap();
    log.root.acts.last().unwrap().actor.clone()
}

fn claude_files(yard: &Yard) -> PathBuf {
    yard.scratch.home().join(".yard/claude")
}

#[test]
fn the_runs_an_earlier_loft_kept_of_a_codex_call_leave_its_queue_whole_and_end_with_their_call() {
    let yard = checking_for_codex();
    let both = format!("cargo clippy && {CHECK}");
    codex::hook(&yard, &codex_call(&yard, "PreToolUse", "x1", &both));
    let keys: Vec<Value> = runs(&yard).iter().map(|run| run["key"].clone()).collect();
    assert_eq!(keys.len(), 2);
    // That `loft` kept each run's key apart, by its call, and a run of another call before it.
    let mut kept = codex::state(&yard);
    kept["runs"] = json!([["x0", NO_RUN], ["x1", keys[0]], ["x1", keys[1]]]);
    fs::write(codex::state_path(&yard), kept.to_string()).unwrap();
    let queued = kept["events"].as_array().unwrap().len();
    codex::hook(&yard, &codex_call(&yard, "PreToolUse", "x2", "git status"));
    let events = codex::state(&yard)["events"].as_array().unwrap().len();
    assert!(events > queued, "the queue goes on: {events} of {queued}");
    assert_eq!(states(&yard), ["running", "running"]);
    codex::hook(&yard, &codex_call(&yard, "PostToolUse", "x1", &both));
    assert_eq!(states(&yard), ["passed", "passed"]);
    let left = codex::state(&yard)["runs"].clone();
    assert_eq!(left.as_array().unwrap().len(), 1, "{left}");
    assert_eq!(
        left[0][0], "x0",
        "a call that ended no hook tells of: {left}"
    );
}

#[test]
fn a_run_a_subagent_started_ends_as_that_subagent_s_act_though_the_end_names_no_agent() {
    let yard = checking_for_codex();
    let of_child = |mut hooked: Value| {
        hooked["agent_id"] = json!("child");
        hooked["agent_type"] = json!("reviewer");
        hooked
    };
    codex::hook(&yard, &of_child(codex::event(&yard, "SubagentStart")));
    let begins = codex_call(&yard, "PreToolUse", "x1", CHECK);
    codex::hook(&yard, &of_child(begins));
    let started = runs(&yard)[0]["started"]["by"].clone();
    assert_eq!(started["agent"], "child", "{started}");
    codex::hook(&yard, &codex_call(&yard, "PostToolUse", "x1", CHECK));
    assert_eq!(states(&yard), ["passed"]);
    let Actor::Agent(agent) = last_actor(&yard.folder(BRANCH)) else {
        panic!("an agent ends the run");
    };
    assert_eq!(agent.subagent.unwrap().id, "child");
}

#[test]
fn a_run_ends_in_the_yard_log_that_holds_it_though_its_worktree_is_on_another_branch_by_then() {
    let mut yard = checking_for_codex();
    codex::hook(&yard, &codex_call(&yard, "PreToolUse", "x1", CHECK));
    let first = yard.git.clone();
    yard.git = on_head("other");
    yard.write("s1", ASK, &[]);
    let other = snapshot(&yard.folder("other"));
    codex::hook(&yard, &codex_call(&yard, "PostToolUse", "x1", CHECK));
    assert_eq!(snapshot(&yard.folder("other")), other);
    assert_eq!(codex::state(&yard)["runs"], json!([]));
    yard.git = first;
    assert_eq!(states(&yard), ["passed"]);
}

#[test]
fn an_exit_code_its_yard_log_cannot_take_yet_waits_and_is_taken_by_a_later_hook_with_its_own_time()
{
    let mut yard = checking_for_codex();
    codex::hook(&yard, &codex_call(&yard, "PreToolUse", "x1", CHECK));
    let mut ended = codex_call(&yard, "PostToolUse", "x1", CHECK);
    ended["tool_response"] = json!({"exit_code": 7});
    // The checkout of another branch takes the folder that this one commits.
    let first = yard.git.clone();
    yard.git = on_head("other");
    let aside = yard.scratch.home().join("aside");
    fs::rename(yard.folder(BRANCH), &aside).unwrap();
    codex::hook(&yard, &ended);
    assert!(!yard.folder(BRANCH).exists(), "nothing is written there");
    // Told again, with another code, the end is the first one still.
    ended["tool_response"] = json!({"exit_code": 0});
    codex::hook(&yard, &ended);
    fs::rename(&aside, yard.folder(BRANCH)).unwrap();
    let root = yard.folder(BRANCH).join("yardlog.yaml");
    let whole = fs::read(&root).unwrap();
    fs::write(&root, "<<<<<<< ours\n").unwrap();
    codex::hook(&yard, &codex::event(&yard, "PostCompact"));
    fs::write(&root, whole).unwrap();
    yard.git = first;
    assert_eq!(states(&yard), ["running"]);
    yard.clock = Clock::fixed(EPOCH + 3600);
    codex::hook(&yard, &codex::event(&yard, "PostCompact"));
    let run = &runs(&yard)[0];
    assert_eq!((&run["state"], &run["exit"]), (&json!("failed"), &json!(7)));
    assert_eq!(run["ended"], EPOCH_TEXT, "{run}");
    assert_eq!(codex::state(&yard)["runs"], json!([]));
}

#[test]
fn an_exit_code_that_waits_is_told_a_last_time_as_the_session_ends() {
    for claude in [true, false] {
        let yard = if claude {
            checking()
        } else {
            checking_for_codex()
        };
        let run = |event: &str| {
            if claude {
                let hooked = match event {
                    "SessionEnd" => input(&yard, event, "s1"),
                    _ => shell_call(&yard, event, "x1", CHECK),
                };
                claude_hook(&yard, &hooked, None);
            } else {
                let hooked = match event {
                    "SessionEnd" => codex::event(&yard, event),
                    _ => codex_call(&yard, event, "x1", CHECK),
                };
                codex::hook(&yard, &hooked);
            }
        };
        run("PreToolUse");
        let aside = yard.scratch.home().join("aside");
        fs::rename(yard.folder(BRANCH), &aside).unwrap();
        run("PostToolUse");
        fs::rename(&aside, yard.folder(BRANCH)).unwrap();
        assert_eq!(runs(&yard)[0]["exit"], Value::Null, "claude: {claude}");
        run("SessionEnd");
        assert_eq!(runs(&yard)[0]["exit"], 0, "claude: {claude}");
    }
}

#[test]
fn an_end_leaves_a_run_that_has_one_as_it_is_and_waits_for_no_yard_log_that_is_closed() {
    let yard = checking_for_codex();
    let both = format!("cargo clippy && {CHECK}");
    codex::hook(&yard, &codex_call(&yard, "PreToolUse", "x1", &both));
    let key = runs(&yard)[0]["key"].as_str().unwrap().to_owned();
    ran(&yard, &["--end", &key, "--exit", "3"]);
    codex::hook(&yard, &codex_call(&yard, "PostToolUse", "x1", &both));
    let exits: Vec<Value> = runs(&yard).iter().map(|run| run["exit"].clone()).collect();
    assert_eq!(exits, [3, 0]);
    codex::hook(&yard, &codex_call(&yard, "PreToolUse", "x2", CHECK));
    let dropped = yard.run(&["close", "--drop", "Not wanted.", "--session", "s1"]);
    assert!(dropped.status.success(), "{dropped:?}");
    codex::hook(&yard, &codex_call(&yard, "PostToolUse", "x2", CHECK));
    assert_eq!(codex::state(&yard)["runs"], json!([]));
}

#[test]
fn a_run_claude_code_started_before_the_upgrade_ends_with_its_call_and_its_file_goes() {
    let yard = checking();
    let begins = shell_call(&yard, "PreToolUse", "toolu.01", CHECK);
    claude_hook(&yard, &begins, None);
    let key = runs(&yard)[0]["key"].as_str().unwrap().to_owned();
    // The earlier `loft` kept the call's runs in a file of its own, and no activity.
    let files = claude_files(&yard);
    fs::remove_file(files.join("activity/s1.json")).unwrap();
    for (file, text) in [
        ("runs/s1/toolu_01", format!("{key}\n")),
        ("runs/s1/toolu_02", "no key".to_owned()),
        ("runs/s2/toolu_01", NO_RUN.to_owned()),
    ] {
        fs::create_dir_all(files.join(file).parent().unwrap()).unwrap();
        fs::write(files.join(file), text).unwrap();
    }
    claude_hook(&yard, &input(&yard, "UserPromptSubmit", "s1"), None);
    assert_eq!(states(&yard), ["running"]);
    assert!(!files.join("runs/s1").exists(), "carried on");
    claude_hook(
        &yard,
        &shell_call(&yard, "PostToolUse", "toolu.01", CHECK),
        None,
    );
    assert_eq!(states(&yard), ["passed"]);
    // A session that ends takes its own files alone.
    assert!(files.join("runs/s2/toolu_01").exists());
    claude_hook(&yard, &input(&yard, "SessionEnd", "s2"), None);
    assert!(!files.join("runs").exists());
}
