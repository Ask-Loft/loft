//! The answer a spec diff gives the intent, through the commands: the spec nodes it names are
//! checked against the tree and the base revision, and a node of the change that neither a point
//! of the intent nor a decision accounts for is refused, each refusal changing no file.

use serde_json::{Value, json};

use super::{SHARE, STORE_A_SHELF_KEY};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};
use crate::yard::assembly::{READING_LIST, SERVED, answering, approve, specifying};

/// The Requirement of the Reading List that holds [`SERVED`], which [`removed`] takes out.
const REFUSE: &str = "00000000-0000-4000-8000-000000000035";
const NOWHERE: &str = "01a1646f-0000-7000-8000-000000000001";

/// Takes out of `yard`'s specification the Requirement [`REFUSE`] with its criterion and their
/// labels.
fn removed(yard: &Yard) {
    let path = yard.scratch.0.join("spec").join(SHARE);
    let text = std::fs::read_to_string(&path).unwrap();
    let at = text.find(&format!("  - key: {REFUSE}")).unwrap();
    std::fs::write(&path, &text[..at]).unwrap();
    for (key, label) in [(REFUSE, "RQ-6"), (SERVED, "AC-7")] {
        let binding = format!("  - key: {key}\n    label: {label}\n");
        yard.scratch.edit("labels.yaml", &binding, "");
    }
}

/// The batch that records the view of the change and sends its answer `answers`, after `first`.
fn batch(first: &[Value], answers: &Value) -> Value {
    let mut answer = answering("spec");
    answer["answers"] = answers.clone();
    let view = json!({"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"});
    let mut batch = first.to_vec();
    batch.extend([view, answer]);
    Value::Array(batch)
}

/// The decision `gone` of the agent, which bears on `node`.
fn decision(node: &str) -> Value {
    json!({"id": "gone", "kind": "decision", "stage": "specify", "title": "Edits are let in",
           "consequence": "A link edits the list.", "takenBy": "agent", "bearsOn": [node]})
}

/// The messages that refuse `batch` sent to `yard`, no file of which changes.
fn refused(yard: &Yard, batch: &Value) -> Vec<String> {
    let before = snapshot(&yard.scratch.0);
    let output = yard.run_with(&["write", "--session", "s1", "--send"], &batch.to_string());
    assert_eq!(output.status.code(), Some(1), "{batch}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let refused = document("write", &output);
    (refused["errors"].as_array().unwrap().iter())
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn an_answer_naming_a_node_that_neither_the_tree_nor_the_base_holds_is_refused_naming_its_key() {
    let yard = specifying(Yard::with_spec());
    let answers = json!([{"to": 1, "metBy": [SERVED, NOWHERE]}]);
    let found = refused(&yard, &batch(&[], &answers));
    assert_eq!(found.len(), 1, "{found:?}");
    for word in ["block `spec`, field `answers`", NOWHERE, "base revision"] {
        assert!(found[0].contains(word), "{word}: {found:?}");
    }
}

#[test]
fn an_answer_that_leaves_out_a_point_is_refused_and_no_file_changes() {
    let yard = specifying(Yard::with_spec());
    let found = refused(&yard, &batch(&[], &json!([])));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("leaves out the point 1"), "{found:?}");
}

#[test]
fn a_node_the_change_removes_is_refused_until_the_answer_or_a_decision_names_it() {
    let yard = specifying(Yard::with_spec());
    removed(&yard);
    let elsewhere = json!([{"to": 1, "metBy": [STORE_A_SHELF_KEY]}]);
    let found = refused(&yard, &batch(&[], &elsewhere));
    assert_eq!(found.len(), 1, "{found:?}");
    for word in ["block `spec`, field `answers`", REFUSE, SERVED, "`bearsOn`"] {
        assert!(found[0].contains(word), "{word}: {found:?}");
    }
    let decided = batch(&[decision(REFUSE)], &elsewhere);
    let sent = yard.write("s1", &decided.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");

    let yard = specifying(Yard::with_spec());
    removed(&yard);
    let named = batch(&[], &json!([{"to": 1, "metBy": [REFUSE]}]));
    let sent = yard.write("s1", &named.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
}

#[test]
fn a_decision_naming_a_node_that_neither_the_tree_nor_the_base_holds_is_refused_naming_its_key() {
    let yard = specifying(Yard::with_spec());
    let found = refused(&yard, &json!([decision(NOWHERE)]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("block `gone`, field `bearsOn`"),
        "{found:?}"
    );
    assert!(found[0].contains(NOWHERE), "{found:?}");
}

#[test]
fn a_read_gives_each_node_the_answer_names_with_its_kind_its_label_and_its_name() {
    let yard = specifying(Yard::with_spec());
    removed(&yard);
    let named = batch(&[], &json!([{"to": 1, "metBy": [READING_LIST, SERVED]}]));
    let sent = yard.write("s1", &named.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let read = yard.read("s1", &[]);
    let nodes = read["yardLog"]["assembly"]["nodes"].as_array().unwrap();
    let node = |key: &str| nodes.iter().find(|node| node["key"] == key).unwrap();
    assert_eq!(
        node(READING_LIST),
        &json!({"key": READING_LIST, "kind": "product", "label": "P-1", "name": "Reading List"})
    );
    // The tree no longer holds it, so the change names it.
    assert_eq!(node(SERVED)["kind"], "criterion");
    assert_eq!(
        node(SERVED)["name"],
        "An edit made through the link is refused."
    );
}
