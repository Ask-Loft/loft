//! The person a Yard Log names, by git's `user.name` and `user.email`, stays on the machine: no
//! entry of the outbox holds either, whether a write puts it or a backfill does.

use std::fs;

use serde_json::{Value, json};

use super::backfill;
use crate::common::served::Served;
use crate::common::yard::events::{event, post};
use crate::common::yard::{Yard, document};
use crate::yard::assembly::{SERVED, approve, planned, specified};
use crate::yard::connected::mode::{entries, outbox};
use crate::yard::connected::sign_in::{remote, set, sign_in};

/// Who the person is in the repositories of these tests.
const PERSON: [&str; 2] = ["Ada Reader", "ada@example.com"];

/// An Assembly in connected mode, turned on by a sign-in, in which the person approved the intent,
/// two spec diffs and the plan, answered a question, took a decision and sent the Assembly back,
/// so that its task went into Build again by an Act of theirs; an agent took a decision too.
fn lived_through() -> Yard {
    let mut yard = Yard::with_spec();
    // Nothing is asked of the remote: a write goes by the sign-in kept.
    sign_in(&yard, &remote(), &["yard"]);
    yard.rebased();
    let yard = planned(set(yard, "true"));
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let turn = ["turn.start", "turn.end"].map(|kind| event(&yard, kind, 0, &json!({})));
    post(&served, &turn);
    let question = json!([{"id": "q1", "kind": "question", "stage": "build",
        "prompt": "Which shelf?", "header": "Shelf",
        "options": [{"label": "Top"}, {"label": "Bottom"}]}]);
    yard.write("s1", &question.to_string(), &["--send"]);
    let answers = json!([{"block": "q1", "labels": ["Top"]}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let decisions = json!([
        {"id": "d1", "kind": "decision", "stage": "build", "title": "Top", "question": "q1",
         "consequence": "It is seen first.", "takenBy": "person", "bearsOn": [SERVED]},
        {"id": "d2", "kind": "decision", "stage": "build", "title": "Oak",
         "consequence": "It holds more.", "takenBy": "agent", "bearsOn": [SERVED]},
    ]);
    let decided = yard.write("s1", &decisions.to_string(), &[]);
    assert_eq!(decided["outcome"], "written", "{decided}");
    let back = ["assembly", "back", "--session", "s1", "--to", "specify"];
    let returned = yard.run(&[&back[..], &["--reason", "Sizes are missing."]].concat());
    assert_eq!(document("assembly-back", &returned)["outcome"], "returned");
    yard.write("s1", &specified("view-2", "spec-2"), &["--send"]);
    approve(&yard, "spec-2");
    yard
}

/// The keys of the versions of blocks that Yard Log holds, sorted: those an agent wrote, and those
/// that name the person as the one who did.
fn written_by(yard: &Yard) -> (Vec<String>, Vec<String>) {
    let read = yard.read("s1", &["--versions"]);
    let stages = read["stages"].as_array().unwrap();
    let blocks = stages
        .iter()
        .flat_map(|stage| std::iter::once(stage).chain(stage["blocks"].as_array().unwrap()));
    let versions = blocks.flat_map(|block| block["versions"].as_array().unwrap());
    let (persons, agents): (Vec<&Value>, Vec<&Value>) =
        versions.partition(|version| version.to_string().contains("\"by\":{\"email\""));
    let keys = |versions: Vec<&Value>| {
        let key = |version: &Value| version["key"].as_str().unwrap().to_owned();
        let mut keys: Vec<String> = versions.into_iter().map(key).collect();
        keys.sort();
        keys
    };
    (keys(agents), keys(persons))
}

/// Holds that no entry waiting in the outbox names the person, that there is one for each version
/// of `agents`, and that there is a record of each other kind.
fn holds_no_person(yard: &Yard, agents: &[String]) {
    let entries = entries(yard);
    for entry in &entries {
        let text = entry.to_string();
        for name in PERSON {
            assert!(!text.contains(name), "{text}");
        }
    }
    let of = |kind: &str| {
        let records = entries.iter().map(|entry| &entry["record"]);
        records.filter(|record| record["record"] == kind).count()
    };
    for kind in ["root", "git", "session"] {
        assert!(of(kind) > 0, "no record of the kind {kind}");
    }
    let versions = entries
        .iter()
        .filter(|e| e["record"]["record"] == "version");
    let mut keys: Vec<&str> = versions
        .map(|entry| entry["record"]["version"]["key"].as_str().unwrap())
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, agents);
}

#[test]
fn no_entry_that_a_write_or_a_backfill_puts_holds_the_person_s_name_or_e_mail_address() {
    let yard = lived_through();
    let (agents, persons) = written_by(&yard);
    assert_eq!(persons.len(), 1, "the task written again into Build");
    holds_no_person(&yard, &agents);
    fs::remove_dir_all(outbox(&yard)).unwrap();
    let (code, done) = backfill(&yard, &[]);
    assert_eq!((code, &done["outcome"]), (Some(0), &json!("put")), "{done}");
    assert_eq!(done["leftOut"], json!([]));
    holds_no_person(&yard, &agents);
}
