//! The Loft mod's observations relayed by `loft yard claude hook --observations`, through the
//! shipped binary with a running page server: a batch read whole, translated into the events of
//! its turns, requests, tool calls and subagents, posted only where every observation is valid,
//! reported posted only once the page server takes it, and sent again after a lost reply to the
//! same events, with nothing of the tools' arguments kept.

mod counted;
mod delivery;
mod rejected;
mod repeated;

use std::fs;
use std::process::Output;

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::stderr;
use crate::common::yard::claude::served as specified;
use crate::common::yard::events::{dir, event, log, merged, open, post, posted_log};
use crate::common::yard::{Yard, document};

/// The time of every observation, as the mod observed it.
const AT: &str = "2026-01-01T10:00:07Z";

/// An observation `id` of `kind` of session `s1`'s main agent in `yard`'s tree, with `more`.
fn observed(yard: &Yard, id: &str, kind: &str, more: &Value) -> Value {
    let observation = json!({"id": id, "kind": kind, "session": "s1", "dir": dir(yard),
        "at": AT});
    merged(observation, more)
}

/// Relays `observations` as a batch of version `version`.
fn relay_versioned(yard: &Yard, version: u64, observations: &[Value]) -> Output {
    let batch = json!({"version": version, "observations": observations});
    let args = ["claude", "hook", "--observations"];
    yard.run_with(&args, &batch.to_string())
}

fn relay(yard: &Yard, observations: &[Value]) -> Output {
    relay_versioned(yard, 1, observations)
}

/// The observations of one turn: its start, a request, a read of the specification, a subagent
/// that edits code, and its end.
fn turn(yard: &Yard) -> Vec<Value> {
    let sub = json!({"id": "a1", "type": "Explore"});
    let tokens = json!({"input": 10, "cacheRead": 100, "cacheWrite": 20, "output": 5});
    let product = format!("{}/spec/products/reading-list/product.yaml", dir(yard));
    vec![
        observed(yard, "o1", "turn.start", &json!({"turn": "t1"})),
        observed(
            yard,
            "o2",
            "request",
            &json!({"turn": "t1", "model": "claude-test-1",
            "tools": ["Read"], "tokens": tokens}),
        ),
        observed(
            yard,
            "o3",
            "tool.start",
            &json!({"tool": "Read", "call": "u1",
            "input": {"file_path": product}}),
        ),
        observed(
            yard,
            "o4",
            "tool.end",
            &json!({"tool": "Read", "call": "u1", "failed": false}),
        ),
        observed(
            yard,
            "o5",
            "subagent.start",
            &json!({"agent": sub, "model": "claude-test-2"}),
        ),
        observed(
            yard,
            "o6",
            "tool.start",
            &json!({"agent": sub, "tool": "Bash", "call": "u2",
            "input": {"command": "loft check && cat src/lib.rs"}}),
        ),
        observed(yard, "o7", "subagent.end", &json!({"agent": sub})),
        observed(yard, "o8", "turn.end", &json!({"turn": "t1"})),
    ]
}

/// The events of session `s1` its agents posted, leaving out a write of Yard Log's.
fn posted(yard: &Yard) -> Vec<Value> {
    posted_log(yard, "s1")
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect()
}

#[test]
fn a_batch_comes_to_the_events_of_its_turns_requests_calls_and_subagents_as_observed() {
    let (yard, _served) = specified();
    let output = relay(&yard, &turn(&yard));
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(document("claude-hook", &output)["outcome"], "posted");
    let events = posted(&yard);
    assert_eq!(
        kinds(&events),
        [
            "turn.start",
            "request",
            "tool.start",
            "tool.end",
            "subagent.start",
            "tool.start",
            "subagent.end",
            "turn.end"
        ]
    );
    for (event, id) in events
        .iter()
        .zip(["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8"])
    {
        assert_eq!(event["eventId"], id, "{event}");
        assert_eq!(event["at"], AT, "{event}");
        assert_eq!(event["host"], "claude-code", "{event}");
        assert_eq!(event["dir"], dir(&yard), "{event}");
    }
    assert_eq!(events[0]["turn"], "t1");
    assert_eq!(events[0]["adapter"]["capabilities"]["consults"], true);
    assert_eq!(events[1]["model"], "claude-test-1");
    assert_eq!(events[1]["tools"], json!(["Read"]));
    assert_eq!(
        events[1]["tokens"],
        json!({"input": 10, "cacheRead": 100, "cacheWrite": 20, "output": 5})
    );
    assert_eq!(events[2]["reads"], json!(["spec"]));
    assert_eq!(events[3]["failed"], false);
    assert_eq!(events[4]["agent"], json!({"id": "a1", "type": "Explore"}));
    assert_eq!(events[4]["model"], "claude-test-2");
    assert_eq!(events[5]["loft"], json!(["check"]));
    assert_eq!(events[5]["reads"], json!(["code"]));
    assert_eq!(events[5]["agent"]["id"], "a1");
    // Claude Code reported no usage of the turn.
    assert!(events[7].get("tokens").is_none(), "{}", events[7]);
}

#[test]
fn an_unsupported_version_or_one_invalid_observation_refuses_the_whole_batch_before_any_post() {
    let (yard, _served) = specified();
    let good = observed(&yard, "ok", "turn.start", &json!({"turn": "t1"}));
    let mut cases: Vec<(&str, Value)> = vec![
        ("a null denial", json!({"denied":null})),
        ("a prompt", json!({"prompt": "the words"})),
        ("a whole input", json!({"tool_input": {"command": "ls"}})),
        ("a result", json!({"tool_response": {"stdout": "x"}})),
        ("another host", json!({"host": "codex"})),
        ("a misplaced field", json!({"input": {"command": "ls"}})),
        ("a tool on a turn's start", json!({"tool": "Bash"})),
        ("a version on a turn's start", json!({"hostVersion": "2.1"})),
        ("a provider on a turn's start", json!({"provider": "a"})),
        (
            "requests dropped by no number",
            json!({"droppedRequests": "1"}),
        ),
    ]
    .into_iter()
    .map(|(case, more)| (case, observed(&yard, "bad", "turn.start", &more)))
    .collect();
    let mut placed = |case, field: &str, value: Value| {
        let mut bad = observed(&yard, "bad", "turn.start", &json!({}));
        bad[field] = value;
        cases.push((case, bad));
    };
    placed("a relative directory", "dir", json!("src"));
    placed("a session that is no id", "session", json!("../outside"));
    placed("a time that is none", "at", json!("yesterday"));
    placed("an unknown kind", "kind", json!("thought"));
    placed("an empty id", "id", json!(""));
    let mut sub = observed(&yard, "bad", "subagent.end", &json!({}));
    sub["agent"] = json!({"id": "../outside", "type": "Explore"});
    cases.push(("an agent that is no id", sub));
    let mut piped = observed(&yard, "bad", "tool.start", &json!({"tool": "Bash"}));
    piped["input"] = json!({"command": "ls", "description": "list"});
    cases.push(("an input field it does not class by", piped));
    cases.push((
        "an id used twice",
        observed(&yard, "ok", "turn.end", &json!({})),
    ));
    for (case, bad) in cases {
        let output = relay(&yard, &[good.clone(), bad]);
        assert_eq!(output.status.code(), Some(1), "{case}");
        let refused = document("claude-hook", &output);
        assert_eq!(refused["outcome"], "error", "{case}: {refused}");
        assert!(posted(&yard).is_empty(), "{case}: {:?}", posted(&yard));
    }
    let output = relay_versioned(&yard, 2, &[good]);
    assert_eq!(output.status.code(), Some(1));
    let refused = document("claude-hook", &output);
    assert!(
        refused["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("version 2"),
        "{refused}"
    );
    assert_eq!(posted(&yard), Vec::<Value>::new());
    assert!(!yard.scratch.home().join(".yard/claude/observed").exists());
}

#[test]
fn a_batch_is_reported_posted_only_once_the_page_server_takes_it_and_goes_whole_on_a_retry() {
    let yard = Yard::with_spec();
    yard.write(
        "s1",
        r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#,
        &[],
    );
    let batch = turn(&yard);
    let output = relay(&yard, &batch);
    assert_eq!(output.status.code(), Some(1), "no page server runs");
    let refused = document("claude-hook", &output);
    assert!(
        refused["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("did not accept")
    );
    let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    // A page server the relay cannot verify takes nothing from it.
    let token = yard.scratch.home().join(".yard/token");
    let kept = fs::read(&token).unwrap();
    fs::write(&token, "another-token\n").unwrap();
    assert_eq!(
        relay(&yard, &batch).status.code(),
        Some(1),
        "an unverified server runs"
    );
    assert_eq!(posted(&yard), Vec::<Value>::new());
    fs::write(&token, kept).unwrap();
    let output = relay(&yard, &batch);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(posted(&yard).len(), batch.len());
}

#[test]
fn a_batch_the_page_server_rejects_part_of_is_not_reported_posted_and_is_refused_again_on_a_retry()
{
    let (yard, served) = specified();
    // The page server already holds an event under the id of the batch's first observation,
    // with another payload, so it rejects that one and records the rest.
    let earlier = event(
        &yard,
        "turn.start",
        1,
        &json!({"eventId": "o1", "turn": "t0", "host": "claude-code"}),
    );
    assert_eq!(post(&served, &[earlier])["recorded"], 1);
    // The first observation comes to no event: its session never worked where Loft is used.
    let plain = crate::common::Scratch::empty();
    let outside = json!({"session": "s9", "dir": plain.0.canonicalize().unwrap()});
    let mut batch = turn(&yard);
    batch.insert(0, observed(&yard, "o0", "turn.start", &outside));
    for attempt in ["first", "retry"] {
        let output = relay(&yard, &batch);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{attempt}: {}",
            stderr(&output)
        );
        let refused = document("claude-hook", &output);
        assert_eq!(refused["outcome"], "error", "{attempt}: {refused}");
        assert!(
            refused["errors"][0]["message"]
                .as_str()
                .unwrap()
                .contains("did not accept"),
            "{attempt}: {refused}"
        );
        // It is named by its place among the observations, not among the events posted.
        assert_eq!(
            refused["errors"][0]["sites"],
            json!([{"path": "/observations/1"}]),
            "{attempt}"
        );
        assert_eq!(refused["errors"].as_array().unwrap().len(), 1, "{attempt}");
    }
    // Without it the rest is taken, and is kept once, however often it is sent.
    batch.remove(1);
    let output = relay(&yard, &batch);
    assert!(output.status.success(), "{}", stderr(&output));
    let events = posted(&yard);
    let ids: Vec<&Value> = events.iter().map(|event| &event["eventId"]).collect();
    assert_eq!(ids, ["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8"]);
    assert_eq!(events[0]["turn"], "t0", "the earlier event stays as it was");
}

#[test]
fn a_batch_sent_again_after_a_lost_reply_keeps_its_events_order_ids_payloads_and_drops() {
    let (yard, _served) = specified();
    let batch = turn(&yard);
    assert!(relay(&yard, &batch).status.success());
    let first = posted(&yard);
    // The reply was lost: the mod sends the batch again, with what it observed meanwhile after
    // dropping two observations it could not keep.
    let mut again = batch.clone();
    again.push(observed(
        &yard,
        "o9",
        "turn.start",
        &json!({"turn": "t2", "dropped": 2}),
    ));
    let output = relay(&yard, &again);
    assert!(output.status.success(), "{}", stderr(&output));
    let events = posted(&yard);
    assert_eq!(events.len(), batch.len() + 1, "each event is kept once");
    assert_eq!(events[..batch.len()], first[..]);
    assert_eq!(events[batch.len()]["eventId"], "o9");
    assert_eq!(events[batch.len()]["dropped"], 2);
    // The events kept for a batch sent again hold nothing of what the calls were given.
    let kept =
        fs::read_to_string(yard.scratch.home().join(".yard/claude/observed/s1.json")).unwrap();
    assert!(!kept.contains("loft check"), "{kept}");
    assert!(!kept.contains("product.yaml"), "{kept}");
}

#[test]
fn a_count_of_dropped_observations_at_its_most_stays_there_and_breaks_no_relay() {
    let (yard, _served) = specified();
    let observed_dir = yard.scratch.home().join(".yard/claude/observed");
    fs::create_dir_all(&observed_dir).unwrap();
    fs::write(
        observed_dir.join("s1.json"),
        json!({"dropped": u64::MAX}).to_string(),
    )
    .unwrap();
    let dropping = observed(
        &yard,
        "o1",
        "turn.start",
        &json!({"turn": "t1", "dropped": 1}),
    );
    let output = relay(&yard, &[dropping]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(posted(&yard)[0]["dropped"], u64::MAX);
}

#[test]
fn an_observation_of_a_session_whose_tree_does_not_use_loft_comes_to_nothing_and_writes_nothing() {
    let (yard, _served) = open();
    let plain = crate::common::Scratch::empty();
    let mut outside = observed(&yard, "o1", "turn.start", &json!({"turn": "t1"}));
    outside["session"] = json!("s9");
    outside["dir"] = json!(plain.0.canonicalize().unwrap());
    let output = relay(&yard, &[outside]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(log(&yard, "s9").is_empty(), "{:?}", log(&yard, "s9"));
    assert!(!yard.scratch.home().join(".yard/claude/observed").exists());
}

#[test]
fn in_one_plain_directory_only_the_session_whose_stage_follows_loft_is_relayed_in_either_order() {
    for first in ["s9", "s1"] {
        let (yard, _served) = open();
        let plain = crate::common::Scratch::empty();
        let place = |session: &str| {
            let mut started = observed(
                &yard,
                &format!("{session}-o1"),
                "turn.start",
                &json!({"turn": "t1"}),
            );
            started["session"] = json!(session);
            started["dir"] = json!(plain.0.canonicalize().unwrap());
            started
        };
        let second = if first == "s9" { "s1" } else { "s9" };
        let output = relay(&yard, &[place(first), place(second)]);
        assert!(
            output.status.success(),
            "{first} first: {}",
            stderr(&output)
        );
        let followed = log(&yard, "s1");
        assert_eq!(kinds(&followed), ["turn.start"], "{first} first");
        assert_eq!(followed[0]["eventId"], "s1-o1", "{first} first");
        assert!(
            log(&yard, "s9").is_empty(),
            "{first} first: {:?}",
            log(&yard, "s9")
        );
        let observed_dir = yard.scratch.home().join(".yard/claude/observed");
        assert!(observed_dir.join("s1.json").exists(), "{first} first");
        assert!(!observed_dir.join("s9.json").exists(), "{first} first");
    }
}

#[test]
fn the_files_of_sessions_long_idle_that_hold_nothing_to_send_again_are_removed() {
    let (yard, _served) = specified();
    let observed_dir = yard.scratch.home().join(".yard/claude/observed");
    fs::create_dir_all(&observed_dir).unwrap();
    let past = std::time::SystemTime::now() - std::time::Duration::from_hours(25);
    for (session, at) in [("old", past), ("recent", std::time::SystemTime::now())] {
        let file = fs::File::create(observed_dir.join(format!("{session}.json"))).unwrap();
        file.set_modified(at).unwrap();
    }
    assert!(relay(&yard, &turn(&yard)).status.success());
    assert!(!observed_dir.join("old.json").exists());
    assert!(observed_dir.join("recent.json").exists());
    assert!(observed_dir.join("s1.json").exists());
}

/// The turn of `plugins/claude/loft/tests/events/observation-cases.ts`, which the mod's suite
/// holds the mod's observations to, with its tree replaced by `tree`.
fn shared_turn(tree: &str) -> Value {
    let text = fs::read_to_string(
        crate::common::workspace().join("plugins/claude/loft/tests/events/observation-cases.ts"),
    )
    .unwrap();
    let marker = "/* observation-cases:start */";
    let start = text.find(marker).unwrap() + marker.len();
    let end = text.find("/* observation-cases:end */").unwrap();
    let mut case: Value = serde_json::from_str(&text[start..end]).unwrap();
    let from = case["tree"].as_str().unwrap().to_owned();
    placed(&mut case, &from, tree);
    case
}

/// `value` with `from` replaced by `tree` in each of its strings, as text and not as JSON, so
/// that a tree whose path JSON escapes is placed whole.
fn placed(value: &mut Value, from: &str, tree: &str) {
    match value {
        Value::String(text) => *text = text.replace(from, tree),
        Value::Array(items) => items.iter_mut().for_each(|item| placed(item, from, tree)),
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|item| placed(item, from, tree)),
        _ => {}
    }
}

#[test]
fn the_shared_turn_is_placed_whole_in_a_tree_whose_path_json_must_escape() {
    let tree = r#"C:\Users\a "quoted" name\shelf"#;
    let case = shared_turn(tree);
    let edit = &case["observations"][2]["input"]["file_path"];
    assert_eq!(edit.as_str(), Some(format!("{tree}/spec/a.yaml").as_str()));
    assert!(!case.to_string().contains("/work/shelf"), "{case}");
}

#[test]
fn the_observations_the_mod_sends_of_a_turn_come_to_the_events_both_suites_name() {
    let (yard, _served) = specified();
    let case = shared_turn(&dir(&yard));
    let observations: Vec<Value> = case["observations"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, facts)| {
            observed(
                &yard,
                &format!("c{n}"),
                facts["kind"].as_str().unwrap(),
                facts,
            )
        })
        .collect();
    let output = relay(&yard, &observations);
    assert!(output.status.success(), "{}", stderr(&output));
    let events = posted(&yard);
    let expected = case["events"].as_array().unwrap();
    assert_eq!(events.len(), expected.len(), "{events:?}");
    for (event, expected) in events.iter().zip(expected) {
        for (field, value) in expected.as_object().unwrap() {
            assert_eq!(&event[field], value, "{field} of {event}");
        }
    }
}

#[test]
fn an_observed_denial_is_distinct_from_an_older_mods_failed_end() {
    for denied in [false, true] {
        let (yard, _served) = specified();
        let mut batch = turn(&yard);
        batch[3]["failed"] = json!(true);
        if denied {
            batch[3]["denied"] = json!(true);
        }
        let result = relay(&yard, &batch);
        assert!(result.status.success(), "{}", stderr(&result));
        let end = &posted(&yard)[3];
        assert_eq!(end["failed"], true);
        assert_eq!(end.get("denied").is_some(), denied);
    }
}
