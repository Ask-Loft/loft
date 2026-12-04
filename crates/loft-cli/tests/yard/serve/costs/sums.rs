//! The sums the page server gives an Assembly's costs beside those by cycle, task, gate round and
//! spec node: by station, each the sum of its cycles; by gate, each the sum of its rounds; under
//! no gate; and each agent apart, a subagent by its session, its id and its type.

use serde_json::{Value, json};

use super::{branch, request, served, totals};
use crate::common::served::log_of;
use crate::common::yard::Yard;
use crate::common::yard::events::{post, tokens};
use crate::yard::assembly::{approve, gated, moving, specified, specifying, started};

/// The input of the entry of `list` whose `field` is `value`.
fn input_of(list: &Value, field: &str, value: &str) -> Value {
    let entries = list.as_array().unwrap();
    let found = entries.iter().find(|entry| entry[field] == value);
    found.map_or(Value::Null, |entry| entry["tokens"]["input"].clone())
}

#[test]
fn a_station_sums_its_cycles_and_a_gate_its_rounds() {
    let yard = started();
    let served = served(&yard);
    post(&served, &[request(&yard, 1, &json!({}))]);
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    let rejected = json!([{"block": "intent", "verdict": "rejected", "reason": "Narrow it."}]);
    yard.answer("s1", &rejected.to_string());
    post(&served, &[request(&yard, 2, &json!({}))]);
    let narrowed = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "intent",
                           "markdown": "Agreed, narrowed.", "gate": "intent-agreed"}]);
    yard.write("s1", &narrowed.to_string(), &["--send"]);
    approve(&yard, "intent");
    post(&served, &[request(&yard, 3, &json!({}))]);
    let back = ["assembly", "back", "--session", "s1", "--to", "order"];
    let returned = yard.run(&[&back[..], &["--reason", "Ask again."]].concat());
    assert!(returned.status.success(), "{returned:?}");
    post(&served, &[request(&yard, 4, &json!({}))]);
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    assert_eq!(sums["cycles"].as_array().map(Vec::len), Some(3), "{sums}");
    assert_eq!(input_of(&sums["stations"], "station", "order"), 3, "{sums}");
    assert_eq!(input_of(&sums["stations"], "station", "specify"), 1);
    assert_eq!(
        input_of(&sums["gates"], "gate", "intent-agreed"),
        3,
        "{sums}"
    );
    assert_eq!(input_of(&sums["gates"], "gate", "spec-approved"), 1);
    let stations: Vec<&Value> = sums["stations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| &entry["station"])
        .collect();
    assert_eq!(stations, ["order", "specify"], "in the order of the line");
}

#[test]
fn the_requests_that_count_toward_no_gate_round_are_held_and_summed_under_no_gate() {
    let yard = specifying(Yard::with_spec());
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    yard.write("s1", &moving("specify", "build"), &[]);
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(&yard, "plan");
    let served = served(&yard);
    post(
        &served,
        &[request(&yard, 1, &json!({})), request(&yard, 2, &json!({}))],
    );
    let text = totals(&yard);
    assert!(text.contains("noGate:\n  input: 2\n"), "{text}");
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    assert_eq!(sums["noGate"]["input"], 2, "{sums}");
}

#[test]
fn each_agent_is_summed_apart_and_a_subagent_by_its_session_id_and_type_for_each_model() {
    let yard = started();
    let served = served(&yard);
    let subagent = |second, id: &str, model: &str| {
        let fields = json!({ "model": model, "agent": { "id": id, "type": "Explore" },
                             "provider": "anthropic", "tokens": tokens(2, 2, 2, 2) });
        request(&yard, second, &fields)
    };
    post(
        &served,
        &[
            request(&yard, 1, &json!({ "provider": "anthropic" })),
            subagent(2, "a1", "haiku"),
            subagent(3, "a2", "haiku"),
            subagent(4, "a2", "sonnet"),
        ],
    );
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    let apart = sums["agentsApart"].as_array().unwrap();
    let rows: Vec<(Value, Value, Value, Value)> = apart
        .iter()
        .map(|row| {
            (
                row["agent"].clone(),
                row["type"].clone(),
                row["model"].clone(),
                row["tokens"]["input"].clone(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (json!("main"), Value::Null, json!("opus"), json!(1)),
            (json!("a1"), json!("Explore"), json!("haiku"), json!(2)),
            (json!("a2"), json!("Explore"), json!("haiku"), json!(2)),
            (json!("a2"), json!("Explore"), json!("sonnet"), json!(2)),
        ],
        "{sums}"
    );
    for row in apart {
        assert_eq!(row["host"], "claude-code", "{row}");
        assert_eq!(row["provider"], "anthropic", "{row}");
    }
    assert_eq!(apart[1]["session"], "s1", "{sums}");
    assert_eq!(
        sums["agents"].as_array().map(Vec::len),
        Some(3),
        "the plain breakdown still sums subagents by type {sums}"
    );
}
