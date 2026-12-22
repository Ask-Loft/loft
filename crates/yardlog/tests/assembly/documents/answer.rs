//! The answer a spec diff gives the intent in place of words: each point of the intent answered
//! once, by the spec nodes that meet it or by why none does, and what the change leaves open.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::codec::ROOT;
use yardlog::record::answer::{Answer, Met};
use yardlog::record::body::{Body, Verdict};
use yardlog::record::intent::{Intent, Reasoned};
use yardlog::record::keys::Key;

use super::{NODE, answering, specifying, viewed};
use crate::assembly::refusals::{refused, refused_sent, says};
use crate::assembly::{decide, facts, read_back, send, started, write};
use crate::common::{context, handle, main_agent};

/// The answer the approval `spec` of `log` holds.
fn held(log: &YardLog) -> Answer {
    match &log.find(&handle("spec")).unwrap().current().body {
        Body::Approval(approval) => approval.answer.clone(),
        other => panic!("not an approval: {other:?}"),
    }
}

/// [`specifying`], with the intent as an earlier `loft` recorded it, its words alone.
fn specifying_words() -> YardLog {
    let mut log = specifying();
    for block in log.stages.iter_mut().flat_map(|file| &mut file.blocks) {
        for version in &mut block.versions {
            if let Body::Approval(approval) = &mut version.body {
                approval.intent = Intent::default();
            }
        }
    }
    log
}

#[test]
fn an_answer_names_the_nodes_that_meet_each_point_and_what_is_left_open_in_place_of_words() {
    let mut log = specifying();
    let answer = answering(&json!({
        "answers": [{"to": 1, "metBy": [NODE], "because": "It holds them all."},
                    {"to": 2, "metBy": [], "because": "Nothing states the floor."}],
        "open": [{"what": "The paint.", "because": "The room decides."}]
    }));
    send(&mut log, &json!([viewed(), answer]), 5);
    let because = |text: &str| Some(text.to_owned());
    assert_eq!(
        held(&log),
        Answer {
            answers: vec![
                Met {
                    to: 1,
                    met_by: vec![Key::parse(NODE).unwrap()],
                    because: because("It holds them all."),
                },
                Met {
                    to: 2,
                    met_by: Vec::new(),
                    because: because("Nothing states the floor."),
                },
            ],
            open: vec![Reasoned {
                what: "The paint.".to_owned(),
                because: because("The room decides."),
            }],
        }
    );
    assert_eq!(read_back(&log), log);
    let file = log
        .files()
        .into_iter()
        .find(|(name, text)| name != ROOT && text.contains("metBy"));
    assert!(!file.unwrap().1.contains("markdown"));
}

#[test]
fn a_spec_diff_written_with_markdown_is_refused_where_the_agreed_intent_holds_aims() {
    let words = answering(&json!({"markdown": "It adds a shelf."}));
    let found = refused(&specifying(), &json!([words]));
    assert!(says(&found, "markdown", "takes its place"), "{found:?}");
}

#[test]
fn a_spec_diff_holds_markdown_and_no_answer_where_the_agreed_intent_holds_no_aims() {
    let log = specifying_words();
    let found = refused(&log, &json!([answering(&json!({}))]));
    assert!(
        says(&found, "answers", "holds no aims to answer"),
        "{found:?}"
    );
    let bare = answering(&json!({"answers": null}));
    assert!(says(&refused(&log, &json!([bare])), "markdown", "is blank"));
    let mut sent = log.clone();
    let words = answering(&json!({"answers": null, "markdown": "It adds a shelf."}));
    send(&mut sent, &json!([viewed(), words]), 5);
    decide(&mut sent, "spec", Verdict::Approved, 6, &facts());
    assert_eq!(sent.assembly().unwrap().pins.len(), 1);
}

#[test]
fn a_block_other_than_a_spec_diff_written_with_an_answer_is_refused_naming_the_field() {
    for (field, value) in [
        ("answers", json!([{"to": 1, "metBy": [NODE]}])),
        ("open", json!([{"what": "The paint.", "because": "Later."}])),
    ] {
        let mut block = json!({"id": "a", "kind": "approval", "stage": "ship", "title": "Ship",
                               "markdown": "Push it.", "gate": "ship-approved"});
        block[field] = value;
        let found = refused(&started(), &json!([block]));
        assert!(
            says(&found, field, "only the `approval` that serves"),
            "{found:?}"
        );
    }
}

/// The faults of the spec diff sent with `answers`, where its view is recorded with it.
fn sent_with(answers: &Value) -> Vec<(String, String)> {
    let answer = answering(&json!({"answers": answers}));
    refused_sent(&specifying(), &json!([viewed(), answer]))
}

#[test]
fn a_point_left_out_or_answered_twice_is_refused_naming_it_and_its_draft_is_written() {
    let out = sent_with(&json!([{"to": 1, "metBy": [NODE]}]));
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(says(&out, "answers", "leaves out the point 2"), "{out:?}");
    assert!(says(&out, "answers", "The floor stays."), "{out:?}");
    let twice = sent_with(
        &json!([{"to": 1, "metBy": [NODE]}, {"to": 2, "metBy": [NODE]},
                                  {"to": 1, "metBy": [NODE]}]),
    );
    assert_eq!(twice.len(), 1, "{twice:?}");
    assert!(
        says(&twice, "answers", "answers more than once the point 1"),
        "{twice:?}"
    );
    let draft = json!([answering(&json!({"answers": []}))]);
    write(&mut specifying(), &draft, &context(&main_agent(), 5));
}

#[test]
fn an_entry_whose_number_is_no_point_of_the_intent_is_refused_naming_the_number() {
    let found = sent_with(
        &json!([{"to": 1, "metBy": [NODE]}, {"to": 2, "metBy": [NODE]},
                                  {"to": 9, "metBy": [NODE]}]),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(says(&found, "answers", "the point 9"), "{found:?}");
    assert!(says(&found, "answers", "are 1 to 2"), "{found:?}");
    let zero = json!([answering(&json!({"answers": [{"to": 0, "metBy": [NODE]}]}))]);
    assert!(yardlog::input::read_batch(&zero).is_err());
}

#[test]
fn an_entry_that_names_no_node_is_refused_where_it_does_not_say_why() {
    let found = sent_with(&json!([{"to": 1, "metBy": [NODE]}, {"to": 2, "because": " "}]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(&found, "answers", "no node that meets the point 2"),
        "{found:?}"
    );
}

#[test]
fn a_thing_left_open_without_its_reason_is_refused_naming_it() {
    let answer = answering(&json!({"open": [{"what": "The paint."}]}));
    let found = refused_sent(&specifying(), &json!([viewed(), answer]));
    assert!(says(&found, "open", "The paint."), "{found:?}");
}

#[test]
fn an_answer_written_again_keeps_each_part_it_leaves_out() {
    let mut log = specifying();
    let open = json!({"open": [{"what": "The paint.", "because": "Later."}]});
    write(
        &mut log,
        &json!([answering(&open)]),
        &context(&main_agent(), 5),
    );
    let before = held(&log);
    let again = json!([answering(&json!({"answers": null}))]);
    write(&mut log, &again, &context(&main_agent(), 6));
    assert_eq!(held(&log), before);
}
