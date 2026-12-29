//! The answer a spec diff gives the intent, through the commands: the spec nodes it names are
//! checked against the tree and the base revision, and a node of the change that neither a point
//! of the intent nor a decision accounts for is refused, each refusal changing no file.

use std::path::Path;

use serde_json::{Value, json};

use super::{SHARE, STORE_A_SHELF_KEY};
use crate::common::served::{Served, log_of};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{
    READING_LIST, SERVED, aims, answering, approve, assembly, moving, sized, specifying,
    started_with,
};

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

#[test]
fn a_read_gives_each_point_of_the_intent_by_its_number_and_what_it_leaves_out() {
    let yard = started_with(Yard::new());
    let intent = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
                         "markdown": "Books lie on the floor.", "gate": "intent-agreed",
                         "aims": aims(), "keeps": ["The `floor` stays."], "size": sized(),
                         "leavesOut": [{"what": "A lamp.", "because": "It is light."}]}]);
    yard.write("s1", &intent.to_string(), &["--send"]);
    let read = yard.read("s1", &[]);
    let body = &block(&read, "intent")["version"]["body"];
    assert_eq!(
        body["aims"],
        json!([{"number": 1, "aim": "A reader keeps a shelf.",
                "because": "Readers lose what they mean to read."}])
    );
    assert_eq!(
        body["keeps"],
        json!([{"number": 2, "what": "The `floor` stays."}])
    );
    assert_eq!(
        body["leavesOut"],
        json!([{"what": "A lamp.", "because": "It is light."}])
    );
}

#[test]
fn a_read_gives_the_size_of_the_work_and_each_sub_assembly_of_its_split_by_its_number() {
    let yard = started_with(Yard::new());
    let aims = json!([{"aim": "A reader keeps a shelf.", "because": "Readers lose books."},
                      {"aim": "A reader shares it.", "because": "Friends ask."}]);
    let split = json!([{"name": "Keep a shelf", "aims": [1], "size": "M",
                        "hiddenBy": "The command is not listed."},
                       {"name": "Share it", "aims": [2], "size": "S", "waitsOn": [1],
                        "hiddenBy": "The link is refused."}]);
    let intent = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
                         "markdown": "Books lie on the floor.", "gate": "intent-agreed",
                         "aims": aims, "size": sized(), "split": split}]);
    let sent = yard.write("s1", &intent.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let read = yard.read("s1", &[]);
    let body = &block(&read, "intent")["version"]["body"];
    assert_eq!(
        body["size"],
        json!({"size": "L", "source": "reach",
               "reach": {"features": 6, "requirements": 20, "criteria": 40, "parts": 3,
                         "tasks": 12}})
    );
    assert_eq!(
        body["split"],
        json!([{"number": 1, "name": "Keep a shelf", "aims": [1], "size": "M",
                "hiddenBy": "The command is not listed."},
               {"number": 2, "name": "Share it", "aims": [2], "size": "S", "waitsOn": [1],
                "hiddenBy": "The link is refused."}])
    );
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let page = log_of(&yard, &served, read["branch"].as_str().unwrap());
    let body = &block(&page, "intent")["version"]["body"];
    assert_eq!(body["split"][1]["name"], "Share it", "{body}");
    assert_eq!(body["size"]["size"], "L", "{body}");
}

#[test]
fn the_read_s_schema_states_the_four_sizes_once_and_each_size_refers_to_them() {
    let schema: Value = serde_json::from_str(crate::schema_json!("yard-read")).unwrap();
    let defs = &schema["$defs"];
    assert_eq!(defs["size"]["enum"], json!(["S", "M", "L", "XL"]));
    assert_eq!(defs["flaggedSize"]["enum"], json!(["L", "XL"]));
    let mut stated = Vec::new();
    stating(&schema, "", &mut stated);
    stated.sort();
    assert_eq!(stated, ["/$defs/flaggedSize", "/$defs/size"]);
    let bodies = defs["body"]["oneOf"].as_array().unwrap();
    let approval = (bodies.iter())
        .map(|body| &body["properties"])
        .find(|fields| fields.get("size").is_some() && fields.get("split").is_some())
        .expect("the body of an approval, which holds an intent's size and split");
    assert_eq!(
        approval["size"]["properties"]["size"],
        json!({"$ref": "#/$defs/size"})
    );
    assert_eq!(
        approval["split"]["items"]["properties"]["size"],
        json!({"$ref": "#/$defs/size"})
    );
    let measure = &defs["assembly"]["properties"]["specDiff"]["properties"]["measure"];
    for size in ["size", "intentSize"] {
        assert_eq!(
            measure["properties"][size]["$ref"], "#/$defs/size",
            "{size}"
        );
    }
}

/// Adds to `stated` the JSON pointer of each schema within `schema`, at `at`, whose own `enum`
/// holds nothing but sizes.
fn stating(schema: &Value, at: &str, stated: &mut Vec<String>) {
    let sizes = [json!("S"), json!("M"), json!("L"), json!("XL")];
    let inner: Vec<(String, &Value)> = match schema {
        Value::Object(fields) => {
            let values = fields.get("enum").and_then(Value::as_array);
            let only_sizes = |values: &Vec<Value>| {
                !values.is_empty() && values.iter().all(|value| sizes.contains(value))
            };
            if values.is_some_and(only_sizes) {
                stated.push(at.to_owned());
            }
            fields
                .iter()
                .map(|(name, value)| (name.clone(), value))
                .collect()
        }
        Value::Array(items) => (items.iter().enumerate())
            .map(|(place, value)| (place.to_string(), value))
            .collect(),
        _ => Vec::new(),
    };
    for (name, value) in inner {
        stating(value, &format!("{at}/{name}"), stated);
    }
}

#[test]
fn a_read_of_a_reach_an_earlier_loft_recorded_without_criteria_gives_none() {
    let yard = started_with(Yard::new());
    let intent = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
                         "markdown": "Books lie on the floor.", "gate": "intent-agreed",
                         "aims": aims(), "size": sized()}]);
    let written = yard.write("s1", &intent.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let branch = yard.read("s1", &[])["branch"].as_str().unwrap().to_owned();
    let stripped = without_criteria(&yard.folder(&branch));
    assert_eq!(stripped, 1, "one reach held criteria");
    let read = yard.read("s1", &[]);
    assert_eq!(read["outcome"], "read", "{read}");
    let body = &block(&read, "intent")["version"]["body"];
    assert_eq!(
        body["size"]["reach"],
        json!({"features": 6, "requirements": 20, "parts": 3, "tasks": 12}),
        "{body}"
    );
}

/// Takes the criteria out of each reach the files under `folder` hold, as an earlier `loft`
/// wrote them, and gives how many it took out.
fn without_criteria(folder: &Path) -> usize {
    let mut taken = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            taken += without_criteria(&path);
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let (left, kept): (Vec<&str>, Vec<&str>) = (text.split_inclusive('\n'))
            .partition(|line| line.trim_start().starts_with("criteria:"));
        if !left.is_empty() {
            std::fs::write(&path, kept.concat()).unwrap();
            taken += left.len();
        }
    }
    taken
}

#[test]
fn a_read_gives_the_answer_the_intent_it_answers_and_the_nodes_beyond_the_intent() {
    let yard = specifying(Yard::with_spec());
    removed(&yard);
    let answers = json!([{"to": 1, "metBy": [STORE_A_SHELF_KEY], "because": "One file holds it."}]);
    let sent = batch(&[decision(REFUSE)], &answers);
    let sent = yard.write("s1", &sent.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let read = yard.read("s1", &[]);
    let body = &block(&read, "spec")["version"]["body"];
    assert_eq!(body["answers"], answers, "{body}");
    assert!(body.get("markdown").is_none(), "{body}");
    let given = &read["yardLog"]["assembly"];
    let answered = &given["specDiff"]["answered"];
    assert_eq!(answered["intent"]["block"], given["intent"]["block"]);
    assert_eq!(answered["intent"]["version"], given["intent"]["version"]);
    let beyond = answered["beyond"].as_array().unwrap();
    assert_eq!(beyond.len(), 1, "{answered}");
    assert_eq!(beyond[0]["node"]["key"], REFUSE);
    assert_eq!(beyond[0]["node"]["kind"], "requirement");
    assert_eq!(beyond[0]["decisions"], json!([block(&read, "gone")["key"]]));

    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let page = log_of(&yard, &served, read["branch"].as_str().unwrap());
    let body = &block(&page, "spec")["version"]["body"];
    assert_eq!(
        body["answers"][0]["becauseHtml"],
        "<p>One file holds it.</p>\n"
    );
}

#[test]
fn a_spec_diff_answers_the_intent_that_was_agreed_when_it_was_sent() {
    let yard = specifying(Yard::with_spec());
    let answers = json!([{"to": 1, "metBy": [SERVED]}]);
    yard.write("s1", &batch(&[], &answers).to_string(), &["--send"]);
    approve(&yard, "spec");
    let first = assembly(&yard)["intent"]["version"].clone();
    let back = ["assembly", "back", "--session", "s1", "--to", "order"];
    let returned = yard.run(&[&back[..], &["--reason", "Say more."]].concat());
    assert!(returned.status.success(), "{returned:?}");
    let again = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
                        "markdown": "Books lie on the wet floor.", "gate": "intent-agreed"}]);
    yard.write("s1", &again.to_string(), &["--send"]);
    approve(&yard, "intent");
    yard.write("s1", &moving("order", "specify"), &[]);
    let later = assembly(&yard);
    assert_ne!(later["intent"]["version"], first);
    let answered = &later["specDiff"]["answered"];
    assert_eq!(answered["intent"]["version"], first, "{later}");
}
