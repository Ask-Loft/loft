//! Native plan updates are mirrored into only the identified caller's active stage.

use serde_json::{Value, json};

use crate::common::Scratch;
use crate::common::yard::{Yard, block};
use crate::yard::assembly;
use crate::yard::codex::{event, hook, plan_update, read};

fn stage(yard: &Yard) {
    yard.write(
        "codex-session",
        r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#,
        &["--host", "codex"],
    );
}

fn plan(yard: &Yard, steps: &[(&str, &str)]) -> Value {
    let mut input = event(yard, "PostToolUse");
    input["tool_use_id"] = json!("plan-call");
    plan_update(input, steps)
}

fn tasks(doc: &Value) -> &[Value] {
    doc["stages"][0]["blocks"].as_array().unwrap()
}

#[test]
fn codex_plan_updates_preserve_task_identity_when_reordered_and_skip_unchanged_versions() {
    let yard = Yard::new();
    stage(&yard);
    hook(
        &yard,
        &plan(&yard, &[("Build", "in_progress"), ("Check", "pending")]),
    );
    let first = read(&yard);
    assert_eq!(tasks(&first).len(), 2, "{first}");
    assert_eq!(tasks(&first)[0]["version"]["body"]["state"], "active");
    assert_eq!(tasks(&first)[1]["version"]["body"]["state"], "open");
    hook(
        &yard,
        &plan(&yard, &[("Check", "pending"), ("Build", "in_progress")]),
    );
    let reordered = read(&yard);
    assert_eq!(first["revision"], reordered["revision"]);
    assert_eq!(tasks(&first)[0]["id"], tasks(&reordered)[0]["id"]);
    hook(
        &yard,
        &plan(&yard, &[("Build", "completed"), ("Check", "in_progress")]),
    );
    let changed = read(&yard);
    assert_eq!(tasks(&changed)[0]["version"]["body"]["state"], "done");
    assert_eq!(tasks(&changed)[1]["version"]["body"]["state"], "active");
    assert!(
        changed.get("lastRead").is_none(),
        "mirroring must not mark a read: {changed}"
    );
}

#[test]
fn renaming_a_codex_step_drops_its_unfinished_task_and_preserves_completed_tasks_and_fixes() {
    let yard = Yard::new();
    stage(&yard);
    hook(
        &yard,
        &plan(
            &yard,
            &[
                ("Done", "completed"),
                ("Rename", "in_progress"),
                ("Fix", "pending"),
            ],
        ),
    );
    let first = read(&yard);
    let mut fix = tasks(&first)[2]["version"]["body"].clone();
    fix["id"] = tasks(&first)[2]["id"].clone();
    fix["kind"] = json!("task");
    fix["stage"] = json!("build");
    fix["type"] = json!("fix");
    yard.write(
        "codex-session",
        &json!([fix]).to_string(),
        &["--host", "codex"],
    );
    hook(
        &yard,
        &plan(&yard, &[("Renamed", "pending"), ("Fix", "in_progress")]),
    );
    let after = read(&yard);
    let blocks = tasks(&after);
    assert_eq!(blocks.len(), 4, "{after}");
    assert_eq!(blocks[0]["version"]["body"]["state"], "done");
    assert_eq!(blocks[1]["version"]["body"]["state"], "dropped");
    assert_eq!(blocks[2]["version"]["body"]["type"], "fix");
    assert_eq!(blocks[2]["version"]["body"]["state"], "active");
    assert_ne!(blocks[1]["id"], blocks[3]["id"]);
}

#[test]
fn a_codex_plan_on_an_assembly_is_mirrored_with_no_spec_node_and_dropped_with_no_reason() {
    let yard = assembly::planned(Yard::with_spec());
    stage(&yard);
    let mirrored = |doc: &Value| -> Vec<Value> {
        let build = block(doc, "build")["blocks"].as_array().unwrap();
        (build.iter())
            .filter(|each| each["id"].as_str().unwrap().starts_with("codex-task-"))
            .map(|each| each["version"]["body"].clone())
            .collect()
    };
    hook(&yard, &plan(&yard, &[("Read the code", "in_progress")]));
    let first = mirrored(&read(&yard));
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0]["state"], "active", "{first:?}");
    assert!(first[0].get("serves").is_none(), "{first:?}");
    hook(&yard, &plan(&yard, &[("Read the tests", "completed")]));
    let after = mirrored(&read(&yard));
    let states: Vec<&Value> = after.iter().map(|body| &body["state"]).collect();
    assert_eq!(states, ["dropped", "done"], "{after:?}");
    assert!(after[1]["commit"].is_string(), "{after:?}");
}

#[test]
fn duplicate_codex_steps_have_distinct_task_ids_within_the_stage() {
    let yard = Yard::new();
    stage(&yard);
    hook(
        &yard,
        &plan(&yard, &[("Check", "in_progress"), ("Check", "pending")]),
    );
    let doc = read(&yard);
    assert_eq!(tasks(&doc).len(), 2);
    assert_ne!(tasks(&doc)[0]["id"], tasks(&doc)[1]["id"]);
}

#[test]
fn failed_malformed_and_unowned_codex_plans_create_no_task_write() {
    let yard = Yard::new();
    stage(&yard);
    let before = read(&yard)["revision"].clone();
    let mut input = plan(&yard, &[("Check", "pending")]);
    input["tool_response"] = json!({"isError":true});
    hook(&yard, &input);
    hook(&yard, &plan(&yard, &[("Check", "invented")]));
    let mut other = plan(&yard, &[("Check", "pending")]);
    other["session_id"] = json!("another-session");
    hook(&yard, &other);
    assert_eq!(read(&yard)["revision"], before);
    let absent = Yard::opted_in();
    hook(&absent, &plan(&absent, &[("Check", "pending")]));
    assert_eq!(read(&absent)["revision"], 0);
}

#[test]
fn codex_hooks_that_release_tasks_outside_a_git_repository_still_answer() {
    // A specification outside git: the hooks serve the directory, and find no Yard Log there.
    let mut yard = Yard::with_spec();
    yard.git = software_plant::GitScenario::outside_repository();
    for name in ["Stop", "Interrupt", "SubagentStop", "SessionEnd"] {
        let mut input = event(&yard, name);
        if name == "SubagentStop" {
            input["agent_id"] = json!("child");
            input["agent_type"] = json!("reviewer");
        }
        assert_eq!(hook(&yard, &input)["hookOutput"], json!({}), "{name}");
    }
}

#[test]
fn a_codex_plan_whose_task_change_yard_refuses_keeps_its_native_response() {
    let yard = Yard::new();
    stage(&yard);
    let closed = yard.run(&["close", "--session", "codex-session", "--host", "codex"]);
    assert!(
        closed.status.success(),
        "{}",
        crate::common::stderr(&closed)
    );
    let before = read(&yard)["revision"].clone();
    let answer = hook(&yard, &plan(&yard, &[("Check", "pending")]));
    assert_eq!(answer["hookOutput"], json!({}));
    assert_eq!(read(&yard)["revision"], before);
}

#[test]
fn a_codex_plan_is_mirrored_into_the_working_stage_of_another_worktree() {
    let yard = Yard::new();
    let there = Scratch::empty();
    let tree = there.0.display().to_string();
    yard.write(
        "codex-session",
        r#"[{"id":"there","kind":"stage","title":"There","status":"active"}]"#,
        &["--host", "codex", "--tree", &tree],
    );
    hook(&yard, &plan(&yard, &[("Build", "in_progress")]));
    let theirs = yard.read("codex-session", &["--host", "codex", "--tree", &tree]);
    let mirrored = &block(&theirs, "there")["blocks"][0];
    assert_eq!(mirrored["kind"], "task", "{theirs}");
    assert_eq!(mirrored["version"]["body"]["state"], "active");
    assert!(!yard.folder(crate::common::yard::BRANCH).exists());
}
