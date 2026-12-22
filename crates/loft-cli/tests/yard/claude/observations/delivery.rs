//! Delivery and classification across directory changes and retries.

use std::fs;

use serde_json::{Value, json};

use super::{observed, posted, relay, specified, turn};
use crate::common::yard::claude::{hook, input};
use crate::common::yard::document;
use crate::common::yard::events::{event, log, open, post, session_file};

/// A request `id` of session `s8`, which has no stage of its own, made in `dir`.
pub(super) fn request_in(
    yard: &crate::common::yard::Yard,
    id: &str,
    dir: &std::path::Path,
) -> Value {
    let mut request = observed(
        yard,
        id,
        "request",
        &json!({"session": "s8", "model": "test",
        "tokens": {"input": 10}}),
    );
    request["dir"] = json!(dir.canonicalize().unwrap());
    request
}

/// The sites a refused relay's errors name.
pub(super) fn sites(output: &std::process::Output) -> Vec<Value> {
    assert_eq!(output.status.code(), Some(1));
    let errors = document("claude-hook", output)["errors"].clone();
    let errors = errors.as_array().unwrap().iter();
    errors
        .flat_map(|error| error["sites"].as_array().unwrap().clone())
        .collect()
}

#[test]
#[cfg(unix)]
fn the_mod_classes_an_absolute_edit_through_its_sessions_linked_directory() {
    let (yard, _served) = specified();
    let link = yard.scratch.home().join("link");
    std::os::unix::fs::symlink(yard.scratch.0.canonicalize().unwrap(), &link).unwrap();
    let edit = observed(
        &yard,
        "e1",
        "tool.start",
        &json!({"dir":link,"tool":"Edit","call":"e1","input":{"file_path":link.join("spec/new.yaml")}}),
    );
    assert!(relay(&yard, &[edit]).status.success());
    assert_eq!(posted(&yard)[0]["edits"], json!(["spec"]));
}

#[test]
#[cfg(unix)]
fn a_path_through_a_link_is_classed_by_the_tree_it_reaches_and_one_beside_it_by_none() {
    let (yard, _served) = specified();
    let tree = yard.scratch.0.canonicalize().unwrap();
    let home = yard.scratch.home().canonicalize().unwrap();
    let plain = crate::common::Scratch::empty();
    let link = home.join("link");
    std::os::unix::fs::symlink(&tree, &link).unwrap();
    std::os::unix::fs::symlink(plain.0.canonicalize().unwrap(), home.join("plain")).unwrap();
    // The session works in the tree by its real path or by the link.
    let (real, within) = (tree.clone(), link.clone());
    let calls = [
        (
            &real,
            "Read",
            json!({"file_path": link.join("spec/new/deep/a.yaml")}),
            "reads",
            "spec",
        ),
        (
            &real,
            "Write",
            json!({"file_path": link.join("src/new.rs")}),
            "edits",
            "code",
        ),
        (
            &within,
            "Edit",
            json!({"file_path": link.join("spec/a.yaml")}),
            "edits",
            "spec",
        ),
        (
            &within,
            "Read",
            json!({"file_path": link.join("notes.md")}),
            "reads",
            "code",
        ),
        (
            &real,
            "Grep",
            json!({"path": link.join("spec")}),
            "reads",
            "spec",
        ),
        (
            &real,
            "Glob",
            json!({"path": link, "pattern": "spec/**"}),
            "reads",
            "spec",
        ),
        (
            &real,
            "Bash",
            json!({"command": format!("cat {}", link.join("spec/a").display())}),
            "reads",
            "spec",
        ),
        (
            &real,
            "Read",
            json!({"file_path": link.join(".git/config")}),
            "reads",
            "other",
        ),
        (
            &real,
            "Edit",
            json!({"file_path": home.join("plain/spec/a.yaml")}),
            "edits",
            "other",
        ),
        (
            &real,
            "Edit",
            json!({"file_path": home.join("nowhere/spec/a.yaml")}),
            "edits",
            "other",
        ),
    ];
    let batch: Vec<Value> = calls
        .iter()
        .enumerate()
        .map(|(n, (dir, tool, input, ..))| {
            let id = format!("c{n}");
            let more = json!({"dir": dir, "tool": tool, "call": id, "input": input});
            observed(&yard, &id, "tool.start", &more)
        })
        .collect();
    assert!(relay(&yard, &batch).status.success());
    let events = posted(&yard);
    assert_eq!(events.len(), calls.len());
    for (event, (_, tool, input, field, class)) in events.iter().zip(&calls) {
        assert_eq!(event[*field], json!([class]), "{tool} {input}");
    }
}

#[test]
fn the_server_hears_an_admitted_session_after_it_moves_to_a_plain_directory() {
    let (yard, _served) = specified();
    let plain = crate::common::Scratch::empty();
    let dir = plain.0.canonicalize().unwrap();
    let mut first = observed(
        &yard,
        "r1",
        "request",
        &json!({"session":"s8","model":"test","tokens":{"input":10}}),
    );
    assert!(relay(&yard, std::slice::from_ref(&first)).status.success());
    assert_eq!(log(&yard, "s8").len(), 1);
    first["id"] = json!("r2");
    first["dir"] = json!(dir);
    assert!(relay(&yard, &[first]).status.success());
    assert_eq!(yard.home_file("session-dirs.json")["s8"], json!(dir));
}

#[test]
fn a_session_is_served_from_its_first_observation_where_loft_is_used_until_it_ends_or_starts_again()
{
    let yard = specified();
    let (yard, _served) = yard;
    let plain = crate::common::Scratch::empty();
    let home = yard.scratch.home();
    let kept = home.join(".yard/claude/observed/s8.json");
    let heard = || yard.home_file("session-dirs.json")["s8"].clone();
    let outside = |id: &str| request_in(&yard, id, &plain.0);
    let inside = |id: &str| request_in(&yard, id, &yard.scratch.0);
    let plain_dir = json!(plain.0.canonicalize().unwrap());
    // One that has yet to work where Loft is used writes nothing.
    assert!(relay(&yard, &[outside("r1")]).status.success());
    assert!(!kept.exists());
    // In one batch, it is served from the observation that shows it on.
    let batch = [outside("r1"), inside("r2"), outside("r3")];
    assert!(relay(&yard, &batch).status.success());
    assert_eq!(heard(), plain_dir);
    // The Yard Log that kept the one made there keeps what the session does elsewhere after it.
    assert_eq!(log(&yard, "s8").len(), 2);
    let known = || fs::read_to_string(&kept).unwrap();
    assert!(!known().contains("\"r1\"") && known().contains("\"r3\""));
    for (event, source) in [("SessionEnd", "other"), ("SessionStart", "resume")] {
        assert!(relay(&yard, &[inside(event)]).status.success());
        let mut renewed = input(&yard, event, "s8");
        renewed["source"] = json!(source);
        renewed["cwd"] = plain_dir.clone();
        hook(&yard, &renewed, None);
        let after = format!("{event}-after");
        assert!(relay(&yard, &[outside(&after)]).status.success());
        assert!(!known().contains(&after), "{event}");
        assert_ne!(heard(), plain_dir, "{event}");
    }
    // A compaction starts no other session.
    assert!(relay(&yard, &[inside("r4")]).status.success());
    let mut compacted = input(&yard, "SessionStart", "s8");
    compacted["source"] = json!("compact");
    hook(&yard, &compacted, None);
    assert!(relay(&yard, &[outside("r5")]).status.success());
    assert_eq!(heard(), plain_dir);
}

#[test]
fn a_request_outside_the_log_breaks_the_estimate_for_an_admitted_session() {
    let (yard, _served) = open();
    let plain = crate::common::Scratch::empty();
    let request = |id: &str, n: u64| {
        observed(
            &yard,
            id,
            "request",
            &json!({"session":"s8","model":"test","tokens":{"input":n,"cacheRead":0,"cacheWrite":0,"output":5}}),
        )
    };
    let mut outside = request("r2", 1000);
    outside["dir"] = json!(plain.0.canonicalize().unwrap());
    let read = observed(
        &yard,
        "e1",
        "tool.start",
        &json!({"session":"s8","tool":"Read","call":"c1","input":{"file_path":"spec/a.yaml"}}),
    );
    let end = observed(
        &yard,
        "e2",
        "tool.end",
        &json!({"session":"s8","tool":"Read","call":"c1","failed":false}),
    );
    for batch in [
        vec![
            observed(
                &yard,
                "start",
                "turn.start",
                &json!({"session":"s8","turn":"t1"}),
            ),
            request("r1", 100),
            read,
            end,
        ],
        vec![outside],
        vec![request("r3", 1100)],
    ] {
        assert!(relay(&yard, &batch).status.success());
    }
    // The prompt grew by the 1,000 tokens read outside: none of them is the read's of `spec/`.
    let report = session_file(&yard, "consultation", "s8").unwrap();
    assert!(report.contains("specReads: 1"), "{report}");
    assert!(!report.contains("spec: 995"), "{report}");
}

#[test]
fn an_observation_id_cannot_be_reused_with_different_counters() {
    let (yard, _served) = specified();
    let mut request = turn(&yard)[1].clone();
    assert!(
        relay(&yard, std::slice::from_ref(&request))
            .status
            .success()
    );
    let first = request.clone();
    request["tokens"]["input"] = json!(200);
    let new = observed(&yard, "new", "turn.start", &json!({"turn": "t2"}));
    let refused = relay(&yard, &[new.clone(), request]);
    assert_eq!(sites(&refused), [json!({"path": "/observations/1"})]);
    assert_eq!(posted(&yard).len(), 1, "nothing of the batch is posted");
    // The same observation is still taken, and so is the other once it is sent without it.
    assert!(relay(&yard, &[first, new]).status.success());
    assert_eq!(posted(&yard).len(), 2);
    assert_eq!(posted(&yard)[0]["tokens"]["input"], 10);
}

#[test]
fn an_observation_id_cannot_be_reused_for_a_call_with_another_argument_of_the_same_class() {
    let (yard, _served) = specified();
    let read = |file: &str| {
        let input =
            json!({"file_path": format!("{}/{file}", crate::common::yard::events::dir(&yard))});
        observed(
            &yard,
            "r",
            "tool.start",
            &json!({"tool": "Read", "call": "c", "input": input}),
        )
    };
    assert!(relay(&yard, &[read("src/SECRET.rs")]).status.success());
    let refused = relay(&yard, &[read("src/other.rs")]);
    assert_eq!(sites(&refused), [json!({"path": "/observations/0"})]);
    let kept = fs::read_to_string(yard.scratch.home().join(".yard/claude/observed/s1.json"));
    assert!(!kept.unwrap().contains("SECRET"));
}

#[test]
fn an_unacknowledged_mid_turn_request_can_be_retried_after_an_idle_day() {
    let (yard, _served) = specified();
    let first = turn(&yard);
    assert!(relay(&yard, &first[..1]).status.success());
    assert!(relay(&yard, &first[1..2]).status.success());
    let old = yard.scratch.home().join(".yard/claude/observed/s1.json");
    let file = fs::File::options().write(true).open(old).unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_hours(25))
        .unwrap();
    drop(file);
    let other = observed(
        &yard,
        "o3",
        "turn.start",
        &json!({"session":"s2","turn":"u"}),
    );
    assert!(relay(&yard, &[other]).status.success());
    let retry = relay(&yard, &first[1..2]);
    assert!(retry.status.success(), "{}", crate::common::stderr(&retry));
    assert_eq!(posted(&yard).len(), 2);
    // Only what may still be sent again is kept of a session so long idle.
    let kept = yard.scratch.home().join(".yard/claude/observed/s1.json");
    let kept: Value = serde_json::from_str(&fs::read_to_string(kept).unwrap()).unwrap();
    let ids: Vec<&Value> = kept["translated"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kept| &kept["id"])
        .collect();
    assert_eq!(ids, [&first[1]["id"]]);
}

#[test]
fn an_argument_for_another_tool_rejects_the_whole_observation_batch() {
    let (yard, _served) = specified();
    let wrong = observed(
        &yard,
        "bad",
        "tool.start",
        &json!({"tool":"Read","call":"c1","input":{"command":"ls"}}),
    );
    let output = relay(&yard, &[turn(&yard)[0].clone(), wrong]);
    assert_eq!(sites(&output), [json!({"path": "/observations/1"})]);
    assert_eq!(posted(&yard), Vec::<Value>::new());
}

#[test]
fn each_tool_takes_the_arguments_that_tell_what_it_does_and_no_other() {
    let (yard, _served) = specified();
    let fields = ["command", "file_path", "notebook_path", "path", "pattern"];
    let tools = [
        ("Bash", &["command"][..]),
        ("Edit", &["file_path"]),
        ("MultiEdit", &["file_path"]),
        ("Write", &["file_path"]),
        ("NotebookEdit", &["notebook_path"]),
        ("Read", &["file_path"]),
        ("NotebookRead", &["notebook_path"]),
        ("Grep", &["path"]),
        ("Glob", &["path", "pattern"]),
        ("WebFetch", &[]),
    ];
    let batch: Vec<Value> = tools
        .iter()
        .flat_map(|(tool, _)| fields.map(|field| (tool, field)))
        .map(|(tool, field)| {
            let id = format!("{tool}-{field}");
            let more = json!({"tool": tool, "call": id, "input": {field: "x"}});
            observed(&yard, &id, "tool.start", &more)
        })
        .collect();
    let wrong: Vec<Value> = tools
        .iter()
        .flat_map(|(_, taken)| fields.map(|field| taken.contains(&field)))
        .enumerate()
        .filter(|(_, taken)| !taken)
        .map(|(place, _)| json!({"path": format!("/observations/{place}")}))
        .collect();
    assert_eq!(sites(&relay(&yard, &batch)), wrong, "each is named at once");
    assert_eq!(posted(&yard), Vec::<Value>::new());
}

#[test]
fn a_batch_that_could_not_be_delivered_names_no_observation() {
    let (yard, served) = specified();
    drop(served);
    let lost = relay(&yard, &turn(&yard));
    assert_eq!(sites(&lost), Vec::<Value>::new());
}

#[test]
fn an_event_the_page_server_could_not_keep_names_no_observation_even_beside_a_reused_id() {
    let (yard, served) = specified();
    // The page server can write no log of session `s8`, whose events a later post may still keep.
    let blocked = yard.scratch.home().join(".yard/events/s8.jsonl");
    fs::create_dir_all(&blocked).unwrap();
    let unkept = request_in(&yard, "r1", &yard.scratch.0);
    for _ in 0..2 {
        let refused = relay(&yard, std::slice::from_ref(&unkept));
        assert_eq!(sites(&refused), Vec::<Value>::new());
    }
    let earlier = json!({"eventId": "o1", "turn": "t0", "host": "claude-code"});
    let earlier = event(&yard, "turn.start", 1, &earlier);
    assert_eq!(post(&served, &[earlier])["recorded"], 1);
    let collides = turn(&yard)[0].clone();
    let refused = relay(&yard, &[unkept.clone(), collides]);
    assert_eq!(sites(&refused), [json!({"path": "/observations/1"})]);
    fs::remove_dir(&blocked).unwrap();
    assert!(relay(&yard, &[unkept]).status.success());
    assert_eq!(log(&yard, "s8").len(), 1);
}

#[test]
fn a_turn_end_keeps_the_usage_reported_for_the_turn() {
    let (yard, _served) = open();
    let mut events = turn(&yard);
    let usage = events[1]["tokens"].clone();
    events.last_mut().unwrap()["tokens"] = usage.clone();
    let output = relay(&yard, &events);
    assert!(
        output.status.success(),
        "{}",
        crate::common::stderr(&output)
    );
    assert_eq!(posted(&yard).last().unwrap()["tokens"], usage);
    // The session's totals count the one request, and not the turn it was made in again.
    let totals = session_file(&yard, "tokens", "s1").unwrap();
    let counted = "\ntokens:\n  input: 10\n  cacheRead: 100\n  cacheWrite: 20\n  output: 5\n";
    assert!(totals.contains(counted), "{totals}");
}

#[test]
fn a_turn_end_carries_no_tools_and_a_subagent_s_end_no_usage() {
    let (yard, _served) = specified();
    let sub = json!({"id": "a1", "type": "Explore"});
    let batch = [
        observed(
            &yard,
            "one",
            "turn.end",
            &json!({"turn": "t1", "tools": ["Read"]}),
        ),
        observed(
            &yard,
            "two",
            "subagent.end",
            &json!({"agent": sub, "tokens": {"input": 1}}),
        ),
    ];
    let named = [
        json!({"path": "/observations/0"}),
        json!({"path": "/observations/1"}),
    ];
    assert_eq!(sites(&relay(&yard, &batch)), named);
}
