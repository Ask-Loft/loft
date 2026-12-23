//! Where the work of a T3 delegate goes: into the worktree and the stage its launcher works in,
//! unless it has a stage of its own or was started in another worktree with a Yard Log of its own.

use serde_json::{Value, json};

use super::{Host, linked};
use crate::common::Scratch;
use crate::common::served::Served;
use crate::common::yard::events::{
    dir, event, merged, open, post, posted_log, session_file, tokens,
};
use crate::common::yard::{Yard, block, document};
use crate::yard::codex::{event as codex_event, hook as codex_hook, plan_update};
use crate::yard::grok_build::native::Client;
use crate::yard::grok_build::stopped;

const THERE: &str = r#"[{"id": "there", "kind": "stage", "title": "There", "status": "active"}]"#;
const OWN: &str = r#"[{"id": "own", "kind": "stage", "title": "Own", "status": "active"}]"#;

fn top(scratch: &Scratch) -> String {
    scratch.0.canonicalize().unwrap().display().to_string()
}

/// The tree a read as `host`'s session `child` acts on, run in `yard`'s own directory.
fn read_tree(yard: &Yard, extra: &[&str]) -> Value {
    yard.read("child", extra)["tree"].clone()
}

/// A request of the Claude Code session `session` in the directory `from`.
fn request(yard: &Yard, session: &str, from: &str) -> Value {
    let request = event(
        yard,
        "request",
        1,
        &json!({"model": "opus", "tokens": tokens(7, 0, 0, 1)}),
    );
    merged(request, &json!({"session": session, "dir": from}))
}

/// The key of the stage `id` of `yard`'s Yard Log.
fn stage(yard: &Yard, id: &str) -> Value {
    block(&yard.read("s1", &[]), id)["key"].clone()
}

/// The last event kept of the Claude Code session `child`.
fn last(yard: &Yard) -> Value {
    posted_log(yard, "child").pop().unwrap()
}

fn served() -> (Yard, Served) {
    let (yard, served) = open();
    linked(
        &yard,
        (Host::Claude, "child"),
        &Host::Claude.main("s1"),
        &dir(&yard),
    );
    (yard, served)
}

#[test]
fn a_delegate_follows_its_launcher_s_working_stage_into_another_worktree() {
    let yard = Yard::new();
    let there = Scratch::empty();
    yard.write("s1", THERE, &["--tree", &top(&there)]);
    assert_eq!(read_tree(&yard, &[]), dir(&yard).as_str());
    let main = Host::Claude.main("s1");
    linked(&yard, (Host::Claude, "child"), &main, &dir(&yard));
    assert_eq!(read_tree(&yard, &[]), top(&there).as_str());
    // So does its subagent, and a delegate of its own.
    let sub = ["--agent", "a1", "--agent-type", "Explore"];
    assert_eq!(read_tree(&yard, &sub), top(&there).as_str());
    let child = Host::Claude.main("child");
    linked(&yard, (Host::Codex, "next"), &child, &dir(&yard));
    let next = yard.read("next", &["--host", "codex"]);
    assert_eq!(next["tree"], top(&there).as_str());
}

#[test]
fn a_delegate_started_in_another_worktree_follows_only_a_task_or_a_stage_of_its_own() {
    let yard = Yard::new();
    let (there, elsewhere) = (Scratch::empty(), Scratch::empty());
    yard.write("s1", THERE, &["--tree", &top(&there)]);
    let main = Host::Claude.main("s1");
    linked(&yard, (Host::Claude, "child"), &main, &top(&elsewhere));
    assert_eq!(read_tree(&yard, &[]), dir(&yard).as_str());
    let sub = ["--agent", "a1", "--agent-type", "Explore"];
    assert_eq!(read_tree(&yard, &sub), dir(&yard).as_str());
    let task = json!([{"id": "read", "kind": "task", "stage": "there", "title": "Read",
        "state": "active", "assignee": Host::Claude.main("child")}]);
    yard.write("s1", &task.to_string(), &["--tree", &top(&there)]);
    assert_eq!(read_tree(&yard, &[]), top(&there).as_str());
}

#[test]
fn a_request_of_a_delegate_counts_toward_the_stage_its_launcher_works_in_as_it_ends() {
    let (yard, served) = served();
    let sent = post(&served, &[request(&yard, "child", &dir(&yard))]);
    assert_eq!(sent["recorded"], 1, "{sent}");
    assert_eq!(last(&yard)["stage"], stage(&yard, "shape"));
    let moved = r#"[{"id": "shape", "kind": "stage", "title": "S", "status": "done"},
        {"id": "next", "kind": "stage", "title": "N", "status": "active"}]"#;
    yard.write("s1", moved, &[]);
    post(&served, &[request(&yard, "child", &dir(&yard))]);
    assert_eq!(last(&yard)["stage"], stage(&yard, "next"));
    let done = r#"[{"id": "next", "kind": "stage", "title": "N", "status": "done"}]"#;
    yard.write("s1", done, &[]);
    post(&served, &[request(&yard, "child", &dir(&yard))]);
    assert_eq!(last(&yard)["stage"], json!(null));
}

#[test]
fn a_request_of_a_delegate_with_a_stage_of_its_own_counts_toward_that_stage() {
    let (yard, served) = served();
    yard.write("child", OWN, &[]);
    post(&served, &[request(&yard, "child", &dir(&yard))]);
    assert_eq!(last(&yard)["stage"], stage(&yard, "own"));
}

#[test]
fn a_delegate_whose_launcher_is_not_known_counts_toward_no_stage() {
    let (yard, served) = open();
    let child = (Host::Claude, "child");
    linked(&yard, child, &json!("unknown"), &dir(&yard));
    post(&served, &[request(&yard, "child", &dir(&yard))]);
    assert_eq!(last(&yard)["stage"], json!(null));
}

#[test]
fn an_event_of_a_delegate_in_a_worktree_with_no_yard_log_is_kept_with_its_launcher_s() {
    let (yard, served) = served();
    let own = Scratch::empty();
    let alone = post(&served, &[request(&yard, "child", &top(&own))]);
    assert_eq!(alone["skipped"], 1, "{alone}");
    // The launcher's event of the same batch says where its work is.
    let batch = [
        request(&yard, "s1", &dir(&yard)),
        request(&yard, "child", &top(&own)),
    ];
    let kept = post(&served, &batch);
    assert_eq!(kept["recorded"], 2, "{kept}");
    assert_eq!(last(&yard)["tree"], dir(&yard).as_str());
    assert_eq!(last(&yard)["stage"], stage(&yard, "shape"));
}

#[test]
fn an_event_of_a_delegate_in_a_worktree_with_a_yard_log_is_kept_there_and_not_with_its_launcher_s()
{
    let (yard, served) = served();
    let own = Scratch::empty();
    let theirs = r#"[{"id": "theirs", "kind": "stage", "title": "T", "status": "active"}]"#;
    yard.write("s9", theirs, &["--tree", &top(&own)]);
    post(&served, &[request(&yard, "s1", &dir(&yard))]);
    post(&served, &[request(&yard, "child", &top(&own))]);
    assert_eq!(last(&yard)["tree"], top(&own).as_str());
    assert_eq!(last(&yard)["stage"], json!(null));
}

#[test]
fn a_native_task_of_a_delegate_is_mirrored_into_its_launcher_s_stage_as_its_own() {
    let yard = Yard::new();
    yard.write("s1", THERE, &[]);
    let main = Host::Claude.main("s1");
    linked(&yard, (Host::Codex, "codex-session"), &main, &dir(&yard));
    let mut plan = codex_event(&yard, "PostToolUse");
    plan["tool_use_id"] = json!("plan-call");
    codex_hook(
        &yard,
        &plan_update(plan, &[("Read the shelf", "in_progress")]),
    );
    let read = yard.read("s1", &[]);
    let mirrored = &read["stages"][0]["blocks"][0];
    assert_eq!(
        mirrored["version"]["body"]["title"], "Read the shelf",
        "{read}"
    );
    let assignee = &mirrored["version"]["body"]["assignee"];
    assert_eq!(*assignee, Host::Codex.main("codex-session"));
}

#[test]
fn the_briefing_of_a_delegate_names_its_launcher_s_working_stage() {
    let yard = Yard::new();
    yard.write("s1", THERE, &[]);
    let brief = || {
        let args = ["read", "--context", "--session", "child"];
        document("read", &yard.run(&args))["context"]["text"].to_string()
    };
    let alone = brief();
    let main = Host::Claude.main("s1");
    linked(&yard, (Host::Claude, "child"), &main, &dir(&yard));
    let told = brief();
    assert!(!alone.contains("working stage is `there`"), "{alone}");
    assert!(told.contains("`there`") && told != alone, "{told}");
}

#[test]
fn a_task_a_delegate_holds_in_its_launcher_s_worktree_opens_again_as_its_session_ends() {
    for client in [Client::Window, Client::Terminal] {
        let yard = Yard::new();
        let there = Scratch::empty();
        yard.write("s0", OWN, &[]);
        stopped(&yard);
        yard.write("s1", THERE, &["--tree", &top(&there)]);
        let host = Host::Grok(client);
        host.begins(&yard, "child", "Read it.");
        linked(
            &yard,
            (host, "child"),
            &Host::Claude.main("s1"),
            &dir(&yard),
        );
        let task = json!([{"id": "read", "kind": "task", "stage": "there", "title": "Read",
            "state": "active", "assignee": host.main("child")}]);
        yard.write("s1", &task.to_string(), &["--tree", &top(&there)]);
        host.hears(&yard, &client.session_end(&yard, "child"));
        let read = yard.read("s1", &["--tree", &top(&there)]);
        let state = &block(&read, "read")["version"]["body"]["state"];
        assert_eq!(state, "open", "{client:?}");
    }
}

#[test]
fn a_damaged_record_of_a_worktree_a_session_wrote_in_leads_no_agent_there() {
    let yard = Yard::new();
    let there = Scratch::empty();
    yard.write("s1", THERE, &["--tree", &top(&there)]);
    let read = || yard.read("s1", &[])["tree"].clone();
    assert_eq!(read(), top(&there).as_str());
    let kept = yard.scratch.home().join(".yard/session-trees.json");
    for damaged in [
        json!(5),
        json!({}),
        json!({"main": null}),
        json!({"main": 5}),
    ] {
        let record = json!({"s1": {top(&there): damaged}}).to_string();
        std::fs::write(&kept, &record).unwrap();
        assert_eq!(read(), dir(&yard).as_str(), "{record}");
    }
}

#[test]
fn the_tokens_and_the_run_of_a_delegate_s_subagent_count_toward_the_launcher_s_stage() {
    let (yard, served) = served();
    let sub = json!({"session": "child", "agent": {"id": "a1", "type": "Explore"}});
    let spent = merged(request(&yard, "child", &dir(&yard)), &sub);
    let begins = event(&yard, "subagent.start", 1, &sub);
    post(&served, &[begins, spent]);
    let shape = stage(&yard, "shape");
    assert_eq!(last(&yard)["stage"], shape);
    let shape = format!("stage: {}", shape.as_str().unwrap());
    for folder in ["tokens", "activity"] {
        let text = session_file(&yard, folder, "child").unwrap();
        assert!(
            text.contains("agent: a1") && text.contains(&shape),
            "{text}"
        );
    }
}
