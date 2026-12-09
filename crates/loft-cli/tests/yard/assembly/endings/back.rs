//! Sending an Assembly back through the commands: `loft yard assembly back`, which an agent runs
//! for the person in the chat, and a rejection in the terminal or on the page that names an
//! earlier station. Each is a return the agent's next read gives; one that names no earlier
//! station, or gives no reason, is refused and changes no file.

use std::process::Output;

use serde_json::{Value, json};

use super::{approved_to_ship, building, pr};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{approve, assembly, gate_states, gated, started};

/// Runs `loft yard assembly back` as session `s1`'s main agent with `args`.
fn back(yard: &Yard, args: &[&str]) -> (Output, Value) {
    let mut all = vec!["assembly", "back", "--session", "s1"];
    all.extend_from_slice(args);
    let output = yard.run(&all);
    let document = document("assembly-back", &output);
    (output, document)
}

#[test]
fn the_person_s_return_in_the_chat_is_recorded_for_them_with_the_agent_and_the_terminal() {
    let yard = building();
    let (output, returned) = back(
        &yard,
        &["--to", "specify", "--reason", "Sizes are missing."],
    );
    assert!(output.status.success(), "{returned}");
    assert_eq!(returned["outcome"], "returned");
    assert_eq!(returned["return"]["from"], "build");
    assert_eq!(returned["return"]["to"], "specify");
    let assembly = assembly(&yard);
    let ret = &assembly["returns"][0];
    assert_eq!(ret["returned"]["act"]["by"]["name"], "Ada Reader", "{ret}");
    assert_eq!(ret["returned"]["act"]["by"]["email"], "ada@example.com");
    assert_eq!(ret["returned"]["channel"], "terminal");
    assert_eq!(ret["returned"]["recordedBy"]["session"], "s1", "{ret}");
    assert_eq!(ret["key"], returned["return"]["key"]);
}

#[test]
fn the_agent_s_next_read_gives_the_station_it_was_sent_back_to_and_the_reason() {
    let yard = building();
    back(&yard, &["--to", "order", "--reason", "The intent changed."]);
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "order");
    assert_eq!(assembly["returns"][0]["reason"], "The intent changed.");
    let ended = assembly["cycles"].as_array().unwrap()[2]["end"].clone();
    assert_eq!(ended["how"], "returned", "{ended}");
    let unpassed: Vec<String> = gate_states(&assembly)
        .into_iter()
        .map(|(_, state)| state)
        .collect();
    assert!(
        unpassed.iter().all(|state| state != "passed"),
        "{unpassed:?}"
    );
}

#[test]
fn a_return_to_no_station_before_the_assembly_s_or_with_no_reason_is_refused_and_changes_nothing() {
    let yard = building();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = back(&yard, &["--to", "qa", "--reason", "Why not."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "station", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("`order`, `specify`"), "{message}");
    let (output, refused) = back(&yard, &["--to", "specify"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "reason", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_plain_yard_log_is_not_sent_back() {
    let yard = Yard::new();
    yard.write(
        "s1",
        r#"[{"id": "s", "kind": "stage", "title": "S", "status": "active"}]"#,
        &[],
    );
    let (output, refused) = back(&yard, &["--to", "order", "--reason", "Why."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "plain", "{refused}");
}

#[test]
fn a_rejection_in_the_terminal_that_names_an_earlier_station_sends_the_assembly_back() {
    let yard = started();
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    approve(&yard, "intent");
    let sent = yard.write(
        "s1",
        &json!([{"id": "q", "kind": "approval", "stage": "specify", "title": "Q",
                 "markdown": "Is the scope right?"}])
        .to_string(),
        &["--send"],
    );
    assert_eq!(sent["outcome"], "written", "{sent}");
    let answers = json!([{"block": "q", "verdict": "rejected", "reason": "Scope it again.",
        "station": "order"}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "order");
    assert_eq!(assembly["returns"][0]["reason"], "Scope it again.");
    assert_eq!(assembly["returns"][0]["returned"]["channel"], "terminal");
}

#[test]
fn a_return_while_the_pull_request_is_open_unpasses_ship_approved_and_keeps_the_pull_request() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    let first = block(&yard.read("s1", &[]), "ship-request")["key"].clone();
    let (output, returned) = back(&yard, &["--to", "qa", "--reason", "Review found a gap."]);
    assert!(output.status.success(), "{returned}");
    let assembly = assembly(&yard);
    let ship = gate_states(&assembly)
        .into_iter()
        .find(|(gate, _)| gate == "ship-approved")
        .unwrap();
    assert_ne!(ship.1, "passed", "{assembly}");
    let pulls = assembly["pulls"].as_array().unwrap();
    assert_eq!(pulls.len(), 1, "{assembly}");
    assert_eq!(pulls[0]["request"], first);
    // The next ship request, once approved, is the one the same pull request serves.
    let again = gated("ship-again", "ship", "ship-approved");
    let sent = yard.write("s1", &again, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "ship-again");
    let (output, recorded) = pr(&yard, "open", &[]);
    assert!(output.status.success(), "{recorded}");
    let next = block(&yard.read("s1", &[]), "ship-again")["key"].clone();
    assert_eq!(recorded["pull"]["request"], next, "{recorded}");
}

#[test]
fn a_rejection_on_the_page_that_names_an_earlier_station_sends_the_assembly_back() {
    let yard = building();
    let plan = gated("plan", "build", "plan-approved");
    yard.write("s1", &plan, &["--send"]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let answers = json!({
        "tree": tree,
        "branch": yard.read("s1", &[])["branch"],
        "answers": [{ "block": "plan", "verdict": "rejected", "reason": "The spec is wrong.",
                      "station": "specify" }],
    });
    let answered = served.post_as_page("/api/answer", &answers);
    assert_eq!(answered.status, 200, "{}", answered.json());
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "specify");
    let ret = &assembly["returns"][0];
    assert_eq!(ret["returned"]["channel"], "page");
    assert_eq!(ret["reason"], "The spec is wrong.");
    assert_eq!(ret["rejections"].as_array().map(Vec::len), Some(1), "{ret}");
}
