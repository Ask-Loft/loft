//! A session that a `loft` before the Yard translator served, heard again by the Claude Yard
//! hook after the upgrade: its plan mode, each agent's answer to whether `spec/` holds a change
//! and the commit before a watched shell call, as `~/.yard/claude/modes.json`, `spec.json` and
//! `heads/<session>/<call>` kept them, go on in the session's activity, and only that session's
//! entries leave those files, as it goes on or ends. A compaction stays the main agent's.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::common::yard::claude::{PRODUCT, guards, hook, input, kinds, moded, running, served};
use crate::common::yard::events::{log, open};

/// The directory the hook keeps its files in.
fn claude(yard: &Yard) -> PathBuf {
    yard.scratch.home().join(".yard/claude")
}

/// Writes `value` as the file `name` of the hook's directory, as the earlier `loft` wrote it.
fn kept_before(yard: &Yard, name: &str, value: &Value) {
    let file = claude(yard).join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, value.to_string()).unwrap();
}

fn read(yard: &Yard, name: &str) -> Option<Value> {
    let text = fs::read_to_string(claude(yard).join(name)).ok()?;
    Some(serde_json::from_str(&text).unwrap())
}

#[test]
fn a_session_in_plan_mode_before_the_upgrade_starts_it_never_again_and_still_ends_it() {
    let (yard, _served) = open();
    kept_before(
        &yard,
        "modes.json",
        &json!({"s1": true, "s2": false, "s3": true}),
    );
    hook(&yard, &moded(&yard, "UserPromptSubmit", "plan"), None);
    hook(&yard, &moded(&yard, "Stop", "default"), None);
    assert_eq!(
        kinds(&yard),
        ["plan.end"],
        "s1's plan mode goes on, then ends"
    );
    let mut other = moded(&yard, "Stop", "default");
    other["session_id"] = json!("s3");
    hook(&yard, &other, None);
    let ended: Vec<_> = log(&yard, "s3")
        .into_iter()
        .map(|e| e["kind"].clone())
        .collect();
    assert_eq!(
        ended,
        ["plan.end"],
        "s3's first hook outside plan mode ends it"
    );
    assert_eq!(read(&yard, "modes.json"), Some(json!({"s2": false})));
    assert_eq!(read(&yard, "activity/s1.json").unwrap()["planning"], false);
}

#[test]
fn what_was_kept_before_stays_until_the_session_s_activity_is_saved_and_is_carried_on_once_it_can_be()
 {
    let (yard, _served) = open();
    kept_before(&yard, "modes.json", &json!({"s1": true, "s2": false}));
    kept_before(&yard, "spec.json", &json!({"s1/main": true}));
    // A file where the activity's folder goes keeps the session's activity from being saved.
    fs::write(claude(&yard).join("activity"), "in the way").unwrap();
    hook(&yard, &moded(&yard, "UserPromptSubmit", "plan"), None);
    assert_eq!(kinds(&yard), Vec::<String>::new(), "nothing is translated");
    assert_eq!(
        read(&yard, "modes.json"),
        Some(json!({"s1": true, "s2": false}))
    );
    assert_eq!(read(&yard, "spec.json"), Some(json!({"s1/main": true})));
    fs::remove_file(claude(&yard).join("activity")).unwrap();
    hook(&yard, &moded(&yard, "UserPromptSubmit", "plan"), None);
    hook(&yard, &moded(&yard, "Stop", "default"), None);
    assert_eq!(
        kinds(&yard),
        ["plan.end"],
        "plan mode goes on, then ends once"
    );
    assert_eq!(read(&yard, "modes.json"), Some(json!({"s2": false})));
    assert_eq!(read(&yard, "spec.json"), None);
    let activity = read(&yard, "activity/s1.json").unwrap();
    assert_eq!(activity["spec"], json!({"main": true}), "{activity}");
}

#[test]
fn each_agent_s_answer_for_spec_before_the_upgrade_is_not_posted_again_until_it_changes() {
    let (mut yard, _served) = served();
    kept_before(
        &yard,
        "spec.json",
        &json!({"s1/main": true, "s1/a-1": true, "s2/main": true}),
    );
    yard.git = yard
        .git
        .clone()
        .with(" M", "spec/products/reading-list/product.yaml");
    let mut ended = input(&yard, "PostToolUse", "s1");
    ended["tool_name"] = json!("Bash");
    hook(&yard, &ended, None);
    yard.rebased();
    hook(&yard, &ended, None);
    let states: Vec<_> = log(&yard, "s1")
        .into_iter()
        .filter(|event| event["kind"] == "spec.state")
        .map(|event| event["changed"].clone())
        .collect();
    assert_eq!(
        states,
        [false],
        "only the change of the kept answer is posted"
    );
    assert_eq!(read(&yard, "spec.json"), Some(json!({"s2/main": true})));
    let activity = read(&yard, "activity/s1.json").unwrap();
    assert_eq!(activity["spec"], json!({"main": false, "a-1": true}));
}

#[test]
fn a_shell_call_watched_before_the_upgrade_still_records_the_mixed_commit_it_made() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &["README.md"]);
    let mut start = running(&yard, "sh scripts/save.sh");
    start["tool_use_id"] = json!("toolu_01-t1");
    hook(&yard, &start, None);
    // The earlier `loft` kept the call's commit in a file of its own, and no activity.
    let activity = claude(&yard).join("activity/s1.json");
    let head = read(&yard, "activity/s1.json").unwrap()["heads"][0][1].clone();
    fs::remove_file(&activity).unwrap();
    kept_before(&yard, "heads/s1/toolu_01-t1", &head);
    yard.git = yard.git.clone().committed("c1", &[PRODUCT, "src/lib.rs"]);
    let mut ended = start;
    ended["hook_event_name"] = json!("PostToolUse");
    hook(&yard, &ended, None);
    assert_eq!(
        guards(&yard),
        [(
            "spec-and-code-in-one-commit".to_owned(),
            "recorded".to_owned()
        )]
    );
    assert!(!claude(&yard).join("heads/s1").exists());
}

#[test]
fn a_session_that_ends_or_comes_back_after_the_upgrade_keeps_nothing_of_what_was_kept_before() {
    let (yard, _served) = open();
    kept_before(&yard, "modes.json", &json!({"s1": true, "s2": true}));
    kept_before(&yard, "spec.json", &json!({"s1/main": true}));
    kept_before(&yard, "heads/s1/toolu_01-t9", &json!({}));
    hook(&yard, &input(&yard, "SessionEnd", "s1"), None);
    assert_eq!(read(&yard, "modes.json"), Some(json!({"s2": true})));
    assert_eq!(read(&yard, "spec.json"), None);
    assert!(!claude(&yard).join("heads/s1").exists());
    assert!(!claude(&yard).join("activity/s1.json").exists());
    // The session comes back under its id: plan mode, kept no longer, has nothing to end.
    hook(&yard, &moded(&yard, "Stop", "default"), None);
    assert_eq!(kinds(&yard), Vec::<String>::new());
}

#[test]
fn a_compaction_is_the_main_agent_s_even_where_the_hook_names_a_subagent() {
    let (yard, _served) = open();
    let mut compacted = input(&yard, "PostCompact", "s1");
    compacted["agent_id"] = json!("a-1");
    compacted["agent_type"] = json!("Explore");
    hook(&yard, &compacted, None);
    let events = log(&yard, "s1");
    assert_eq!(kinds(&yard), ["compaction"]);
    assert!(events[0].get("agent").is_none(), "{}", events[0]);
}

#[test]
fn entering_plan_mode_during_a_failed_save_does_not_start_the_same_plan_twice() {
    let (yard, _served) = open();
    fs::create_dir_all(claude(&yard)).unwrap();
    let obstruction = claude(&yard).join("activity");
    fs::write(&obstruction, "blocked").unwrap();
    let mut enter = moded(&yard, "PostToolUse", "default");
    enter["tool_name"] = json!("EnterPlanMode");
    hook(&yard, &enter, None);
    fs::remove_file(obstruction).unwrap();
    hook(&yard, &moded(&yard, "UserPromptSubmit", "plan"), None);
    assert_eq!(kinds(&yard), ["plan.start"]);
}

#[test]
fn a_watched_call_whose_file_name_was_escaped_survives_an_upgrade() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &["README.md"]);
    let mut start = running(&yard, "sh scripts/save.sh");
    start["tool_use_id"] = json!("toolu.01-t1");
    hook(&yard, &start, None);
    // The earlier `loft` kept the call's commit in a file of its own, and no activity.
    let activity = claude(&yard).join("activity/s1.json");
    let head = read(&yard, "activity/s1.json").unwrap()["heads"][0][1].clone();
    fs::remove_file(&activity).unwrap();
    kept_before(&yard, "heads/s1/toolu_01-t1", &head);
    yard.git = yard.git.clone().committed("c1", &[PRODUCT, "src/lib.rs"]);
    let mut ended = start;
    ended["hook_event_name"] = json!("PostToolUse");
    hook(&yard, &ended, None);
    assert_eq!(
        guards(&yard),
        [(
            "spec-and-code-in-one-commit".to_owned(),
            "recorded".to_owned()
        )]
    );
    assert!(!claude(&yard).join("heads/s1").exists());
}

#[test]
fn a_call_started_after_the_upgrade_takes_no_commit_kept_for_an_earlier_one_named_alike() {
    // The second commits where no specification lies, so the guards keep no commit before it.
    for elsewhere in [false, true] {
        let (mut yard, _served) = served();
        let home = yard.scratch.home().display().to_string();
        let command = if elsewhere {
            format!("git -C {home} commit -m x")
        } else {
            "sh scripts/save.sh".to_owned()
        };
        yard.git = yard.git.clone().committed("c0", &["README.md"]);
        let mut other = running(&yard, "sh scripts/save.sh");
        other["tool_use_id"] = json!("other");
        hook(&yard, &other, None);
        let head = read(&yard, "activity/s1.json").unwrap()["heads"][0][1].clone();
        fs::remove_file(claude(&yard).join("activity/s1.json")).unwrap();
        kept_before(&yard, "heads/s1/toolu_01-t1", &head);
        // The mixed commit was made before this call, whose id an earlier `loft` would have
        // written as it wrote the other's.
        yard.git = yard.git.clone().committed("c1", &[PRODUCT, "src/lib.rs"]);
        let mut start = running(&yard, &command);
        start["tool_use_id"] = json!("toolu.01-t1");
        hook(&yard, &start, None);
        let mut ended = start;
        ended["hook_event_name"] = json!("PostToolUse");
        hook(&yard, &ended, None);
        assert_eq!(guards(&yard), [], "{command}");
    }
}
