//! The two documents the rest of an Assembly's work answers to: the intent, with the work's size
//! and its split, and the spec diff with its answer to the intent, which gives each sub-assembly
//! of the split its part and the task of Build that works it, and by which a move of its base
//! touches it.

mod answer;
mod base_move;
mod beyond;
mod intent;
mod main_returns;
mod main_unsplit;
mod parts;
mod size;
mod sizing;
mod specify;
mod split;
mod sub_assembly_part;
pub(super) mod sub_assembly_start;
mod sub_assembly_tasks;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::record::body::Verdict;

use super::{NODE, decide, facts, gated, move_to, send, started, view};

/// An Assembly at Specify whose agreed intent holds two points: an aim, and a thing it keeps.
fn specifying() -> YardLog {
    let mut log = started();
    let mut intent = gated(
        "intent-agreed",
        "order",
        "intent-agreed",
        "Books lie on the floor.",
    );
    intent["keeps"] = json!(["The floor stays."]);
    send(&mut log, &json!([intent]), 1);
    decide(&mut log, "intent-agreed", Verdict::Approved, 2, &facts());
    move_to(&mut log, "order", "specify", 3);
    log
}

/// The view the spec diff follows.
fn viewed() -> Value {
    view("spec-view", "specify")
}

/// The approval `spec` of the spec diff, which answers both points of [`specifying`]'s intent but
/// for the fields `fields` gives.
fn answering(fields: &Value) -> Value {
    let mut block = json!({"id": "spec", "kind": "approval", "stage": "specify", "title": "Spec",
                           "gate": "spec-approved",
                           "answers": [{"to": 1, "metBy": [NODE]}, {"to": 2, "metBy": [NODE]}]});
    for (name, value) in fields.as_object().unwrap() {
        block[name] = value.clone();
    }
    block
}
