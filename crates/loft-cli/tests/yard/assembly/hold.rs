//! Pausing and resuming an Assembly through the commands an agent runs for the person in the
//! chat: `loft yard assembly pause` keeps the Assembly at its station and cycle with the person's
//! reason and the branch's head, and `loft yard assembly resume` lifts the pause. A second pause, a
//! resume of an Assembly the person did not pause and either of a plain Yard Log are refused, and
//! change no file.

use std::process::Output;

use serde_json::{Value, json};

use super::{STARTED, assembly, started};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};

/// Runs `loft yard assembly <action>` as session `s1`'s main agent with `args`.
fn hold(yard: &Yard, action: &str, args: &[&str]) -> (Output, Value) {
    let mut all = vec!["assembly", action, "--session", "s1"];
    all.extend_from_slice(args);
    let output = yard.run(&all);
    let document = document(&format!("assembly-{action}"), &output);
    (output, document)
}

#[test]
fn the_person_s_pause_in_the_chat_is_recorded_for_them_at_the_assembly_s_station_and_cycle() {
    let yard = started();
    let cycle = assembly(&yard)["cycle"].clone();
    let (output, paused) = hold(&yard, "pause", &["--reason", "Lunch first."]);
    assert!(output.status.success(), "{paused}");
    assert_eq!(paused["outcome"], "paused");
    assert_eq!(paused["assembly"]["station"], "order");
    assert_eq!(paused["pause"]["reason"], "Lunch first.");
    assert_eq!(paused["pause"]["head"], STARTED);
    let assembly = assembly(&yard);
    assert_eq!(assembly["state"], "paused", "{assembly}");
    assert_eq!(assembly["station"], "order");
    assert_eq!(assembly["cycle"], cycle);
    let pause = &assembly["pauses"][0];
    assert_eq!(pause["key"], paused["pause"]["key"]);
    assert_eq!(pause["cause"], "person");
    assert_eq!(
        pause["paused"]["act"]["by"]["name"], "Ada Reader",
        "{pause}"
    );
    assert_eq!(pause["paused"]["act"]["by"]["email"], "ada@example.com");
    assert_eq!(pause["paused"]["channel"], "terminal");
    assert_eq!(pause["paused"]["recordedBy"]["session"], "s1", "{pause}");
}

#[test]
fn the_person_s_resume_in_the_chat_lifts_the_pause_with_the_session_and_host_that_recorded_it() {
    let yard = started();
    hold(&yard, "pause", &[]);
    let (output, resumed) = hold(&yard, "resume", &[]);
    assert!(output.status.success(), "{resumed}");
    assert_eq!(resumed["outcome"], "resumed");
    let assembly = assembly(&yard);
    assert_eq!(assembly["state"], "at work", "{assembly}");
    let lifted = &assembly["pauses"][0]["resumed"];
    assert_eq!(lifted["channel"], "terminal", "{lifted}");
    assert_eq!(lifted["recordedBy"]["session"], "s1");
    assert_eq!(lifted["recordedBy"]["host"], "claude-code");
}

#[test]
fn a_second_pause_and_a_resume_of_an_assembly_the_person_did_not_pause_are_refused_and_change_nothing()
 {
    let yard = started();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = hold(&yard, "resume", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "unpaused", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    hold(&yard, "pause", &[]);
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = hold(&yard, "pause", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "paused", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_plain_yard_log_is_neither_paused_nor_resumed() {
    let yard = Yard::new();
    let note = json!([{"id": "n", "kind": "note", "stage": "s", "title": "N", "markdown": "N."}]);
    let stage = json!([{"id": "s", "kind": "stage", "title": "S", "status": "active"}]);
    yard.write("s1", &stage.to_string(), &[]);
    yard.write("s1", &note.to_string(), &[]);
    for action in ["pause", "resume"] {
        let (output, refused) = hold(&yard, action, &[]);
        assert_eq!(output.status.code(), Some(1), "{refused}");
        assert_eq!(refused["errors"][0]["kind"], "plain", "{refused}");
    }
}
