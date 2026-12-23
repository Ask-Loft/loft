//! How a session of either client reaches the page server: every hook posts what waits, a call told of
//! at once is kept once, and what was not taken goes again, in order and under its own ids.

use std::fs;

use serde_json::{Value, json};

use super::super::native::{CLIENTS, all, waiting};
use super::super::{HOOK, HOST, but, context, log, open, prompt, root, start};
use crate::common::served::Served;
use crate::common::yard::EPOCH_TEXT;
use crate::common::yard::events::posted_log;
use crate::yard::agents::on_request::on_request;
use crate::yard::grok_build::activity::served;
use crate::yard::grok_build::native::Tool;
use crate::yard::grok_build::{state, state_path, together, told};

const LIST: Tool = Tool::Runs("ls");

fn ids(events: &[Value]) -> Vec<String> {
    let ids = events
        .iter()
        .map(|event| event["eventId"].as_str().unwrap().to_owned());
    ids.collect()
}

#[test]
fn a_start_a_resume_and_a_request_that_is_briefed_join_the_page_server_as_the_session_s_own_caller()
{
    let (yard, _served) = served();
    let resumed = but(&start(&yard, "s3"), "source", "resume");
    for hook in [start(&yard, "s2"), resumed, prompt(&yard, "s4", "Use Yard")] {
        let key = format!("{HOST}~{}", hook["session_id"].as_str().unwrap());
        assert!(
            !fs::read_to_string(yard.scratch.home().join(".yard/sessions.json"))
                .unwrap_or_default()
                .contains(&key)
        );
        context(&yard, &hook);
        assert_eq!(yard.home_file("sessions.json")[&key], EPOCH_TEXT, "{hook}");
    }
    // One that waits is told how to ask, and is not heard.
    let yard = on_request(yard);
    context(&yard, &start(&yard, "s5"));
    assert!(
        yard.home_file("sessions.json")
            .get(format!("{HOST}~s5"))
            .is_none()
    );
}

#[test]
fn what_waited_for_a_page_server_reaches_it_in_order_and_a_lost_answer_doubles_none() {
    for client in CLIENTS {
        let yard = open();
        all(
            &yard,
            &[
                client.prompt(&yard, "s2", 1, "Go on"),
                client.begins(&yard, "s2", "one", LIST),
            ],
        );
        let kept = state(&yard, HOST, "s2");
        assert_eq!(kept["events"].as_array().unwrap().len(), 2);
        fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
        let _served = Served::start(&yard, &[]);
        // A start posts what an earlier run of the session left.
        context(&yard, &client.start(&yard, "s2"));
        let sent = ids(kept["events"].as_array().unwrap());
        assert_eq!(ids(&log(&yard, "s2")), sent, "{client:?}");
        // The page server kept a batch whose answer the hook never saw, which it sends again.
        let mut lost = state(&yard, HOST, "s2");
        lost["in_flight"] = kept["events"].clone();
        fs::write(state_path(&yard, HOST, "s2"), lost.to_string()).unwrap();
        all(
            &yard,
            &[
                client.ran(&yard, "s2", ("one", LIST), &json!({})),
                client.stop(&yard, "s2"),
            ],
        );
        let events = log(&yard, "s2");
        assert_eq!(
            told(&events),
            ["turn.start", "tool.start one", "tool.end one", "turn.end"]
        );
        assert_eq!(ids(&events)[..2], sent, "{client:?}");
        assert_eq!(waiting(&yard), Vec::<Value>::new());
    }
}

#[test]
fn a_receipt_that_rejects_part_of_a_batch_leaves_the_rest_for_the_next_hook_under_its_own_ids() {
    let (yard, _served) = served();
    let client = CLIENTS[0];
    context(&yard, &client.start(&yard, "s2"));
    all(&yard, &[client.prompt(&yard, "s2", 1, "Go on")]);
    // The page server cannot write this log, and says so of the events that go to it.
    let blocked = format!("{HOST}~blocked");
    let path = yard
        .scratch
        .home()
        .join(format!(".yard/events/{blocked}.jsonl"));
    fs::create_dir(&path).unwrap();
    let of = |session: &str, call: &str| {
        json!({"host": HOST, "session": session, "dir": root(&yard), "at": EPOCH_TEXT,
            "kind": "tool.start", "tool": "Bash", "call": call, "eventId": format!("id-{call}")})
    };
    let batch = [of("s2", "one"), of("blocked", "two"), of("s2", "three")];
    let mut held = state(&yard, HOST, "s2");
    held["in_flight"] = json!(batch);
    fs::write(state_path(&yard, HOST, "s2"), held.to_string()).unwrap();
    all(&yard, &[client.begins(&yard, "s2", "four", LIST)]);
    let taken = ["turn.start", "tool.start one", "tool.start three"];
    assert_eq!(told(&log(&yard, "s2")), taken);
    assert_eq!(told(&waiting(&yard)), ["tool.start two", "tool.start four"]);
    fs::remove_dir(&path).unwrap();
    all(
        &yard,
        &[client.ran(&yard, "s2", ("four", LIST), &json!({}))],
    );
    let whole = [&taken[..], &["tool.start four", "tool.end four"]].concat();
    assert_eq!(told(&log(&yard, "s2")), whole);
    assert_eq!(ids(&posted_log(&yard, &blocked)), ["id-two"]);
    assert_eq!(waiting(&yard), Vec::<Value>::new());
}

#[test]
fn hooks_that_run_at_once_keep_every_call_once_though_each_is_told_of_twice() {
    for client in CLIENTS {
        let (yard, _served) = served();
        let prompt = client.prompt(&yard, "s2", 1, "Go on");
        together(&HOOK, &yard, &[prompt.clone(), prompt]);
        let names = ["one", "two", "three", "four"];
        let begins = names.map(|call| client.begins(&yard, "s2", call, LIST));
        together(&HOOK, &yard, &[&begins[..], &begins[..]].concat());
        let ran = names.map(|call| client.ran(&yard, "s2", (call, LIST), &json!({})));
        together(&HOOK, &yard, &[&ran[..], &ran[..]].concat());
        all(&yard, &[client.stop(&yard, "s2")]);
        assert_eq!(waiting(&yard), Vec::<Value>::new());
        let events = log(&yard, "s2");
        let mut kinds = told(&events);
        kinds.sort_unstable();
        let calls = |kind: &str| names.map(|call| format!("{kind} {call}"));
        let mut whole = [calls("tool.start"), calls("tool.end")].concat();
        whole.extend(["turn.start", "turn.end"].map(str::to_owned));
        whole.sort_unstable();
        assert_eq!(kinds, whole, "{client:?}");
        let mut own = ids(&events);
        own.sort_unstable();
        own.dedup();
        assert_eq!(own.len(), events.len(), "each event has an id of its own");
    }
}
