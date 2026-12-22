//! The runs of an Assembly's declared checks through the commands: `loft yard assembly run`
//! records the start of a run of each check of the agent's working stage the shell command runs,
//! and nothing where it runs none; their end with the exit code; a read gives each run with how
//! it stands; and `loft yard write` keeps the summary the agent writes. No command line beyond
//! the check as declared reaches `.yard/`.

use serde_json::{Map, Value, json};

use super::building as at_build;
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::{hook, input};
use crate::common::yard::events::{described, log, merged, post};
use crate::common::yard::{EPOCH_TEXT, Yard, block, document};
use crate::yard::codex;

/// The check the Build stage declares.
const CHECK: &str = "cargo nextest run";

/// An Assembly at Build, its stage `build` active for session `s1` and declaring [`CHECK`].
pub fn building() -> Yard {
    let yard = at_build(Yard::with_spec());
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK]}]);
    let written = yard.write("s1", &declared.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard
}

/// `loft yard assembly run` with `args`, as session `s1`'s main agent.
pub fn ran(yard: &Yard, args: &[&str]) -> Value {
    let all = [&["assembly", "run"][..], args, &["--session", "s1"]].concat();
    document("assembly-run", &yard.run(&all))
}

/// A run of `check`, as session `s1`'s main agent, that ends with `exit`; its key.
pub fn check(yard: &Yard, check: &str, exit: &str) -> String {
    let key = begun(&ran(yard, &["--command", check]));
    let ended = ran(yard, &["--end", &key, "--exit", exit]);
    assert_eq!(ended["outcome"], "ended", "{ended}");
    key
}

/// The key of the one run `started` tells of.
fn begun(started: &Value) -> String {
    assert_eq!(started["outcome"], "started", "{started}");
    let runs = started["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1, "{started}");
    runs[0]["key"].as_str().unwrap().to_owned()
}

/// Records session `s1` as heard now, as the page server records its mod's beat.
fn heard_now(yard: &Yard) {
    let home = yard.scratch.home().join(".yard");
    std::fs::create_dir_all(&home).unwrap();
    let heard: Map<String, Value> = std::iter::once(("s1".to_owned(), json!(EPOCH_TEXT))).collect();
    std::fs::write(home.join("sessions.json"), Value::Object(heard).to_string()).unwrap();
}

/// The runs of the stage `build`, as session `s1`'s read gives them.
pub fn runs(yard: &Yard) -> Vec<Value> {
    block(&yard.read("s1", &[]), "build")["runs"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// Every file under `.yard/`, as text.
fn yard_text(yard: &Yard) -> String {
    snapshot(&yard.scratch.0.join(".yard"))
        .into_values()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

#[test]
fn a_run_of_a_declared_check_is_recorded_from_start_to_end_and_read_failed_by_its_exit_code() {
    let yard = building();
    heard_now(&yard);
    let started = ran(&yard, &["--command", "cd crates && cargo nextest run"]);
    let key = begun(&started);
    assert_eq!(started["runs"][0]["check"], CHECK);
    assert_eq!(started["runs"][0]["stage"], "build");
    assert_eq!(runs(&yard)[0]["state"], "running");
    let ended = ran(&yard, &["--end", &key, "--exit", "101"]);
    assert_eq!(ended["outcome"], "ended", "{ended}");
    let run = &runs(&yard)[0];
    assert_eq!(run["key"], key.as_str());
    assert_eq!(run["check"], CHECK);
    assert_eq!(run["state"], "failed");
    assert_eq!(run["exit"], 101);
    assert_eq!(run["seconds"], 0);
    assert_eq!(run["started"]["by"]["session"], "s1", "{run}");
}

#[test]
fn a_stage_written_again_with_no_checks_keeps_those_it_declared() {
    let yard = building();
    let done = json!([{"id": "build", "kind": "stage", "title": "build", "status": "done"}]);
    let written = yard.write("s1", &done.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let read = yard.read("s1", &[]);
    let stage = block(&read, "build");
    assert_eq!(stage["version"]["body"]["status"], "done", "{stage}");
    assert_eq!(
        stage["version"]["body"]["checks"],
        json!([CHECK]),
        "{stage}"
    );
}

#[test]
fn a_command_that_runs_no_declared_check_records_nothing() {
    let yard = building();
    let before = snapshot(&yard.scratch.0.join(".yard"));
    for command in [
        "cargo build --release",
        "cargo nextest run | tail -5",
        "cargo nextest run; echo done",
        "cargo nextest run a_shelf_opens",
        "git commit -m 'It passes cargo nextest run'",
    ] {
        let ran = ran(&yard, &["--command", command]);
        assert_eq!(ran["outcome"], "unmatched", "{command}: {ran}");
    }
    assert_eq!(snapshot(&yard.scratch.0.join(".yard")), before);
}

#[test]
fn a_command_that_runs_several_declared_checks_records_a_run_of_each_with_its_one_exit_code() {
    let yard = building();
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK, "cargo clippy"]}]);
    yard.write("s1", &declared.to_string(), &[]);
    let started = ran(&yard, &["--command", "cargo clippy && cargo nextest run"]);
    let keys: Vec<&str> = (started["runs"].as_array().unwrap().iter())
        .map(|run| run["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys.len(), 2, "{started}");
    let ended = ran(
        &yard,
        &["--end", keys[0], "--end", keys[1], "--exit", "101"],
    );
    assert_eq!(ended["runs"].as_array().unwrap().len(), 2, "{ended}");
    let mut read: Vec<(String, i64)> = (runs(&yard).iter())
        .map(|run| (run["check"].to_string(), run["exit"].as_i64().unwrap()))
        .collect();
    read.sort();
    let quoted = |check: &str| json!(check).to_string();
    assert_eq!(read, [(quoted("cargo clippy"), 101), (quoted(CHECK), 101)]);
}

#[test]
fn no_command_line_but_the_declared_check_s_is_written_under_yard() {
    let yard = building();
    ran(
        &yard,
        &["--command", "API_TOKEN=hunter2 curl https://example.com"],
    );
    let command = "cd shelves && SECRET=hunter2 cargo nextest run > report.txt";
    check(&yard, command, "0");
    let text = yard_text(&yard);
    assert!(text.contains(CHECK), "{text}");
    for kept in ["hunter2", "API_TOKEN", "curl", "cd shelves", "report.txt"] {
        assert!(!text.contains(kept), "`{kept}` is under .yard/");
    }
}

#[test]
fn a_run_with_no_end_reads_as_interrupted_once_its_agent_s_session_stopped() {
    let yard = building();
    ran(&yard, &["--command", CHECK]);
    // No page server ever heard session `s1`: it has stopped.
    assert_eq!(runs(&yard)[0]["state"], "interrupted");
    heard_now(&yard);
    assert_eq!(runs(&yard)[0]["state"], "running");
}

#[test]
fn ending_a_run_that_ended_already_is_refused_and_changes_nothing() {
    let yard = building();
    let key = check(&yard, CHECK, "0");
    let before = snapshot(&yard.scratch.0.join(".yard"));
    let again = ran(&yard, &["--end", &key, "--exit", "1"]);
    assert_eq!(again["outcome"], "refused", "{again}");
    assert_eq!(again["errors"][0]["kind"], "ended");
    assert_eq!(snapshot(&yard.scratch.0.join(".yard")), before);
}

/// A Claude Code hook `event` of session `s1`'s main agent for its shell call `call` running
/// `command`.
pub fn shell_call(yard: &Yard, event: &str, call: &str, command: &str) -> Value {
    let mut hooked = input(yard, event, "s1");
    hooked["tool_name"] = json!("Bash");
    hooked["tool_use_id"] = json!(call);
    hooked["tool_input"] = json!({"command": command});
    if event == "PostToolUse" {
        hooked["tool_response"] = clean();
    }
    hooked
}

/// Claude Code's result of a shell command that ran to its end with no error.
fn clean() -> Value {
    json!({"stdout": "", "stderr": "", "interrupted": false, "isImage": false})
}

#[test]
fn claude_code_s_hooks_record_a_run_before_its_shell_call_and_its_exit_code_after_it() {
    let yard = building();
    heard_now(&yard);
    let command = "cd crates && cargo nextest run";
    hook(&yard, &shell_call(&yard, "PreToolUse", "c1", command), None);
    assert_eq!(runs(&yard)[0]["state"], "running");
    hook(
        &yard,
        &shell_call(&yard, "PostToolUse", "c1", command),
        None,
    );
    hook(&yard, &shell_call(&yard, "PreToolUse", "c2", command), None);
    let mut failed = shell_call(&yard, "PostToolUseFailure", "c2", command);
    failed["error"] = json!("Exit code 3\nerror: 1 test failed");
    hook(&yard, &failed, None);
    hook(
        &yard,
        &shell_call(&yard, "PreToolUse", "c3", "cargo build"),
        None,
    );
    hook(&yard, &shell_call(&yard, "PreToolUse", "c4", command), None);
    let mut timed_out = shell_call(&yard, "PostToolUseFailure", "c4", command);
    timed_out["error"] = json!("Command timed out after 2m 0s");
    hook(&yard, &timed_out, None);
    let ran: Vec<(Value, Value)> = (runs(&yard).iter())
        .map(|run| (run["state"].clone(), run["exit"].clone()))
        .collect();
    assert_eq!(
        ran,
        [
            (json!("passed"), json!(0)),
            (json!("failed"), json!(3)),
            (json!("running"), Value::Null)
        ]
    );
}

#[test]
fn a_run_claude_code_goes_on_with_in_the_background_has_no_end_as_its_call_ends() {
    let yard = building();
    heard_now(&yard);
    let mut asked = shell_call(&yard, "PreToolUse", "c1", CHECK);
    asked["tool_input"]["run_in_background"] = json!(true);
    hook(&yard, &asked, None);
    asked["hook_event_name"] = json!("PostToolUse");
    hook(&yard, &asked, None);
    // The person sent this one to the background while it ran.
    hook(&yard, &shell_call(&yard, "PreToolUse", "c2", CHECK), None);
    let mut sent = shell_call(&yard, "PostToolUse", "c2", CHECK);
    sent["tool_response"]["backgroundTaskId"] = json!("b1");
    hook(&yard, &sent, None);
    let states: Vec<Value> = (runs(&yard).iter())
        .map(|run| run["state"].clone())
        .collect();
    assert_eq!(states, ["running", "running"]);
}

#[test]
fn a_claude_code_call_that_does_not_say_how_its_command_exited_leaves_its_run_with_no_end() {
    let yard = building();
    heard_now(&yard);
    let ran = "PostToolUse";
    let failed = "PostToolUseFailure";
    let exits: Vec<Value> = [
        // It takes an exit code of 1 that a command such as `diff` means something by for no error.
        (ran, json!({"returnCodeInterpretation": "Files differ"})),
        (ran, json!({"interrupted": true})),
        (ran, json!({"backgroundedByUser": true})),
        (ran, json!({"exitCode": 0, "exit_code": 1})),
        (ran, json!({"exitCode": "0"})),
        (ran, json!(null)),
        (ran, json!("done")),
        (failed, json!({"error": "Exit code 0"})),
        (
            failed,
            json!({"error": "Exit code 137", "is_interrupt": true}),
        ),
        // What it says plainly stands.
        (ran, json!({"exitCode": 5})),
        (ran, json!({"returnCodeInterpretation": "", "exit_code": 0})),
        (
            failed,
            json!({"error": "Exit code 9", "is_interrupt": false}),
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(at, (event, said))| {
        let call = format!("c{at}");
        hook(&yard, &shell_call(&yard, "PreToolUse", &call, CHECK), None);
        let mut ended = shell_call(&yard, event, &call, CHECK);
        let told = if event == ran {
            &mut ended["tool_response"]
        } else {
            &mut ended
        };
        *told = if said.is_object() {
            merged(told.take(), &said)
        } else {
            said
        };
        hook(&yard, &ended, None);
        runs(&yard)[at]["exit"].clone()
    })
    .collect();
    let none = vec![Value::Null; 9];
    assert_eq!(exits, [none, vec![json!(5), json!(0), json!(9)]].concat());
}

#[test]
fn claude_code_s_hooks_end_each_run_of_a_call_that_runs_several_declared_checks() {
    let yard = building();
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK, "cargo clippy"]}]);
    yard.write("s1", &declared.to_string(), &[]);
    let command = "cargo clippy && cargo nextest run";
    for event in ["PreToolUse", "PostToolUse"] {
        hook(&yard, &shell_call(&yard, event, "c1", command), None);
    }
    let states: Vec<Value> = (runs(&yard).iter())
        .map(|run| run["state"].clone())
        .collect();
    assert_eq!(states, ["passed", "passed"]);
}

/// Session `s1`'s consultation file, its live copy or its folder's, on the branch `feature` that
/// [`Yard::with_spec`] works on.
fn consultation(yard: &Yard) -> Option<String> {
    let name = "consultation/s1.yaml";
    std::fs::read_to_string(yard.live("feature").join(name))
        .or_else(|_| std::fs::read_to_string(yard.folder("feature").join(name)))
        .ok()
}

/// The `shell` events of session `s1`'s event log.
fn shells(yard: &Yard) -> Vec<Value> {
    (log(yard, "s1").into_iter())
        .filter(|event| event["kind"] == "shell")
        .collect()
}

#[test]
fn a_shell_command_that_runs_no_declared_check_is_counted_by_its_programs_and_keeps_no_command_line()
 {
    let yard = building();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    post(&served, &[described(&yard, true)]);
    let command = "SECRET=hunter2 cargo build --release && git status --short";
    hook(&yard, &shell_call(&yard, "PreToolUse", "c1", command), None);
    hook(&yard, &shell_call(&yard, "PreToolUse", "c2", CHECK), None);
    let shells = shells(&yard);
    assert_eq!(
        shells.len(),
        1,
        "a declared check is a run, not a program: {shells:?}"
    );
    assert_eq!(shells[0]["programs"], json!(["cargo", "git"]));
    let text = consultation(&yard).expect("the consultation file is written");
    assert!(text.starts_with("format: yardconsult/2\n"), "{text}");
    let counted = "programs:\n      - program: \"cargo\"\n        count: 1\n      - program: \
                   \"git\"\n        count: 1\n";
    assert!(text.contains(counted), "{text}");
    let written = format!("{text}{}{}", yard_text(&yard), shells[0]);
    for kept in ["hunter2", "SECRET", "--release", "--short"] {
        assert!(!written.contains(kept), "`{kept}` was kept: {written}");
    }
}

#[test]
fn a_shell_command_of_an_agent_whose_yard_log_is_not_an_assembly_s_is_counted_by_no_program() {
    let (yard, served) = crate::common::yard::claude::served();
    post(&served, &[described(&yard, true)]);
    hook(
        &yard,
        &shell_call(&yard, "PreToolUse", "c1", "cargo build"),
        None,
    );
    assert_eq!(shells(&yard), Vec::<Value>::new());
}

#[test]
fn codex_s_hook_queues_the_programs_of_a_shell_command_that_runs_no_declared_check() {
    let yard = building();
    let mut hooked = codex::event(&yard, "PreToolUse");
    hooked["tool_name"] = json!("Bash");
    hooked["tool_use_id"] = json!("x1");
    hooked["tool_input"] = json!({"command": "API_TOKEN=hunter2 make deploy"});
    codex::hook(&yard, &hooked);
    let queued = codex::state(&yard)["events"].clone();
    let shell = (queued.as_array().unwrap().iter())
        .find(|event| event["kind"] == "shell")
        .expect("a `shell` event is queued");
    assert_eq!(shell["programs"], json!(["make"]));
    for kept in ["hunter2", "API_TOKEN", "deploy"] {
        assert!(!queued.to_string().contains(kept), "`{kept}` was kept");
    }
}

#[test]
fn codex_s_hooks_record_a_run_before_its_shell_call_and_its_exit_code_after_it() {
    let yard = building();
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK, "cargo clippy"]}]);
    let args = ["write", "--session", "codex-session", "--host", "codex"];
    let written = document("write", &yard.run_with(&args, &declared.to_string()));
    assert_eq!(written["outcome"], "written", "{written}");
    let call = |name: &str| {
        let mut hooked = codex::event(&yard, name);
        hooked["tool_name"] = json!("Bash");
        hooked["tool_use_id"] = json!("x1");
        hooked["tool_input"] = json!({"command": "cargo clippy && cargo nextest run"});
        hooked
    };
    codex::hook(&yard, &call("PreToolUse"));
    let mut ended = call("PostToolUse");
    ended["tool_response"] = json!({"exit_code": 4});
    codex::hook(&yard, &ended);
    let runs = runs(&yard);
    assert_eq!(runs.len(), 2, "one of each declared check: {runs:?}");
    for run in &runs {
        assert_eq!((&run["state"], &run["exit"]), (&json!("failed"), &json!(4)));
        assert_eq!(run["started"]["by"]["host"], "codex", "{run}");
    }
    assert_eq!(codex::state(&yard)["runs"], json!([]));
}

#[test]
fn a_summary_written_in_a_batch_is_kept_with_its_run_and_one_naming_no_run_is_refused() {
    let yard = building();
    heard_now(&yard);
    let key = check(&yard, CHECK, "1");
    let summary = "412 ran, 1 failed: `a_shelf_opens`.";
    let batch = json!([{"kind": "summary", "run": key, "markdown": summary}]);
    let written = yard.write("s1", &batch.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let run = &runs(&yard)[0];
    assert_eq!(run["summary"], summary);
    assert_eq!((&run["exit"], &run["state"]), (&json!(1), &json!("failed")));
    let unknown = "01a2fc00-0000-7000-8000-000000000001";
    let batch = json!([{"kind": "summary", "run": unknown, "markdown": "Ran."}]);
    let refused = yard.write("s1", &batch.to_string(), &[]);
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("block `#1`, field `run`"), "{message}");
}

#[test]
fn a_run_ends_with_its_own_call_s_exit_code_though_a_subagent_runs_and_the_agent_s_stage_moved() {
    let yard = at_build(Yard::with_spec());
    let stage = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                        "checks": [CHECK]}]);
    let caller = ["--host", "codex"];
    yard.write("codex-session", &stage.to_string(), &caller);
    let call = |name: &str, id: &str| {
        let mut hooked = codex::event(&yard, name);
        hooked["tool_name"] = json!("Bash");
        hooked["tool_use_id"] = json!(id);
        hooked["tool_input"] = json!({"command": CHECK});
        hooked
    };
    codex::hook(&yard, &call("PreToolUse", "c1"));
    // A hook that names no agent may be the subagent's from now on.
    let mut subagent = codex::event(&yard, "SubagentStart");
    subagent["agent_id"] = json!("child");
    subagent["agent_type"] = json!("reviewer");
    codex::hook(&yard, &subagent);
    let there = crate::common::Scratch::with_reading_list();
    let tree = there.0.display().to_string();
    let elsewhere = json!([{"id": "own", "kind": "stage", "title": "Own", "status": "active"}]);
    let args = [&caller[..], &["--tree", &tree]].concat();
    yard.write("codex-session", &elsewhere.to_string(), &args);
    let ended = |id| {
        let mut ended = call("PostToolUse", id);
        ended["tool_response"] = json!({"exit_code": 101});
        codex::hook(&yard, &ended);
        runs(&yard)[0]["exit"].clone()
    };
    assert_eq!(ended("c2"), Value::Null, "the end of another call");
    assert_eq!(ended("c1"), 101);
}
