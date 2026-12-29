//! Where each request made for an Assembly lies on its line, as its totals file holds it: in the
//! cycle it was made in, in the task its agent had active or under no task, and in the open round
//! of the gate of the cycle's station; and the sums of the tasks counted toward each spec node.

use serde_json::{Value, json};
use software_plant::Clock;

use super::{branch, key_of, request, served, totals};
use crate::common::EPOCH;
use crate::common::served::log_of;
use crate::common::yard::Yard;
use crate::common::yard::events::{event, log, merged, post, tokens};
use crate::yard::assembly::{
    approve, assembly, gated, moving, specified, specifying, started, started_with,
};

/// The Requirement of the Reading List labeled RQ-2.
const RQ_2: &str = "00000000-0000-4000-8000-00000000002b";
/// Another node of the Reading List.
const OTHER_NODE: &str = "00000000-0000-4000-8000-00000000002c";

/// The task `id` at Intent in the state `state`, serving `serves`.
fn task(id: &str, state: &str, serves: &[&str]) -> String {
    json!([{"id": id, "kind": "task", "stage": "order", "title": id, "state": state,
            "serves": serves}])
    .to_string()
}

#[test]
fn a_request_made_for_an_assembly_counts_toward_the_cycle_it_was_made_in_by_the_cycle_s_key() {
    let yard = specifying(Yard::new());
    let at_specify = assembly(&yard)["cycle"].as_str().unwrap().to_owned();
    let served = served(&yard);
    post(&served, &[request(&yard, 1, &json!({}))]);
    let text = totals(&yard);
    let cycles = format!("cycles:\n  - cycle: {at_specify}\n    input: 1\n");
    assert!(text.contains(&cycles), "{text}");
    let plain = Yard::new();
    plain.write("s1", crate::common::yard::ASK, &[]);
    let served = super::served(&plain);
    post(&served, &[request(&plain, 1, &json!({}))]);
    let text = totals(&plain);
    for field in ["cycles:", "tasks:", "noTask:", "rounds:"] {
        assert!(
            !text.contains(field),
            "a plain Yard Log's request has no {field} {text}"
        );
    }
}

#[test]
fn a_request_counts_toward_the_task_its_agent_has_active_and_one_made_with_none_under_no_task() {
    let yard = started();
    let served = served(&yard);
    post(&served, &[request(&yard, 1, &json!({}))]);
    yard.write("s1", &task("t1", "active", &[]), &[]);
    let t1 = key_of(&yard, "t1");
    post(&served, &[request(&yard, 2, &json!({}))]);
    yard.write("s1", &task("t1", "done", &[]), &[]);
    post(&served, &[request(&yard, 3, &json!({}))]);
    let text = totals(&yard);
    assert!(
        text.contains(&format!("tasks:\n  - task: {t1}\n    input: 1\n")),
        "{text}"
    );
    assert!(text.contains("noTask:\n  input: 2\n"), "{text}");
}

#[test]
fn a_request_that_names_a_done_task_of_its_agent_counts_toward_it_and_another_agent_s_toward_none()
{
    let yard = started();
    let served = served(&yard);
    let assigned = |id: &str, session: &str, state: &str| {
        json!({"id": id, "kind": "task", "stage": "order", "title": id, "state": state,
               "assignee": {"host": "claude-code", "session": session}})
    };
    let batch = json!([
        assigned("mine", "s1", "done"),
        assigned("theirs", "s2", "done"),
        assigned("now", "s1", "active")
    ]);
    let written = yard.write("s1", &batch.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let [mine, now] = ["mine", "now"].map(|id| key_of(&yard, id));
    post(
        &served,
        &[
            request(&yard, 1, &json!({"task": "mine"})),
            request(&yard, 2, &json!({"task": "theirs"})),
            request(&yard, 3, &json!({})),
            request(&yard, 4, &json!({})),
        ],
    );
    let text = totals(&yard);
    let counted = |task: &str, input: u32| format!("  - task: {task}\n    input: {input}\n");
    assert!(text.contains(&counted(&mine, 1)), "{text}");
    assert!(text.contains(&counted(&now, 2)), "{text}");
    assert!(!text.contains(&key_of(&yard, "theirs")), "{text}");
    assert!(text.contains("noStage:\n  input: 1\n"), "{text}");
}

#[test]
fn a_gate_s_round_stays_open_until_the_agent_sends_a_version_of_its_block_which_closes_it() {
    let yard = started();
    let at_order = assembly(&yard)["cycle"].as_str().unwrap().to_owned();
    let served = served(&yard);
    post(&served, &[request(&yard, 1, &json!({}))]);
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    post(&served, &[request(&yard, 2, &json!({}))]);
    let rejected = json!([{"block": "intent", "verdict": "rejected", "reason": "Narrow it."}]);
    let answered = yard.answer("s1", &rejected.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    post(
        &served,
        &[request(&yard, 3, &json!({})), request(&yard, 4, &json!({}))],
    );
    let text = totals(&yard);
    let rounds = "rounds:
  - gate: intent-agreed
    round: 1
    input: 1
    cacheRead: 1
    cacheWrite: 1
    output: 1
  - gate: intent-agreed
    round: 2
    input: 2
";
    assert!(text.contains(rounds), "{text}");
    let cycle = format!("cycles:\n  - cycle: {at_order}\n    input: 4\n");
    assert!(
        text.contains(&cycle),
        "every request counts toward the cycle {text}"
    );
}

#[test]
fn requests_made_after_the_last_version_a_station_sent_count_toward_its_cycle_and_stage_and_no_gate()
 {
    let yard = specifying(Yard::with_spec());
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    yard.write("s1", &moving("specify", "build"), &[]);
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(&yard, "plan");
    let at_build = assembly(&yard)["cycle"].as_str().unwrap().to_owned();
    let build = key_of(&yard, "build");
    let served = served(&yard);
    post(&served, &[request(&yard, 1, &json!({}))]);
    let text = totals(&yard);
    assert!(
        text.contains(&format!("cycles:\n  - cycle: {at_build}\n    input: 1\n")),
        "{text}"
    );
    assert!(
        text.contains(&format!("stages:\n  - stage: {build}\n    input: 1\n")),
        "{text}"
    );
    assert!(!text.contains("rounds:"), "{text}");
}

#[test]
fn a_task_s_counts_count_toward_each_spec_node_it_serves_and_the_nodes_sums_overlap() {
    let yard = started_with(Yard::with_spec());
    let served = served(&yard);
    yard.write("s1", &task("t1", "active", &[RQ_2, OTHER_NODE]), &[]);
    post(&served, &[request(&yard, 1, &json!({}))]);
    yard.write("s1", &task("t1", "done", &[RQ_2, OTHER_NODE]), &[]);
    yard.write("s1", &task("t2", "active", &[RQ_2]), &[]);
    post(&served, &[request(&yard, 2, &json!({}))]);
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    let input_of = |node: &str| {
        let nodes = sums["nodes"].as_array().unwrap();
        let found = nodes.iter().find(|entry| entry["node"] == node).unwrap();
        found["tokens"]["input"].clone()
    };
    assert_eq!(input_of(RQ_2), 2, "{sums}");
    assert_eq!(input_of(OTHER_NODE), 1, "{sums}");
    assert_eq!(sums["all"]["input"], 2, "the nodes' sums overlap {sums}");
    assert_eq!(sums["tasks"].as_array().unwrap().len(), 2, "{sums}");
}

#[test]
fn only_a_turn_s_group_of_requests_of_the_main_agent_counts_where_that_stood_as_the_turn_ended() {
    let mut yard = started();
    let served = served(&yard);
    yard.write("s1", &task("earlier", "active", &[]), &[]);
    let earlier = key_of(&yard, "earlier");
    // Ten seconds past ten, after what the events tell of and before they come.
    yard.clock = Clock::fixed(EPOCH + 36_010);
    yard.write("s1", &task("earlier", "done", &[]), &[]);
    yard.write("s1", &task("later", "active", &[]), &[]);
    let asks = json!([{"id": "ask", "kind": "question", "stage": "order", "prompt": "Which?",
        "header": "Which", "options": [{"label": "A", "detail": "a"}, {"label": "B", "detail": "b"}]}]);
    let sent = yard.write("s1", &asks.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let later = key_of(&yard, "later");
    let toward = |second: u32, kind: &str, more: &Value| {
        let told = post(&served, &[event(&yard, kind, second, more)]);
        assert_eq!(told["recorded"], 1, "{told}");
        let line = log(&yard, "s1").pop().unwrap();
        assert_eq!(line["kind"], kind, "{line}");
        let task = line["placed"]["task"].clone();
        // The submission sent since was not open while the turn ran.
        let open = line["submissions"].as_array().unwrap().len();
        assert_eq!(open, usize::from(task != earlier), "{line}");
        task
    };
    let group = json!({"model": "m", "tokens": tokens(1, 0, 0, 0), "group": {"calls": 2}});
    assert_eq!(toward(1, "request", &group), earlier);
    // One of the very second of the change is as the change left it, and a later one as things stand.
    for second in [10, 20] {
        assert_eq!(toward(second, "request", &group), later, "{second}");
    }
    // What it says of a stage, a task or a place is not asked: Yard Log alone says it.
    let place = json!({"cycle": "another", "task": later});
    let forged = json!({"stage": later, "placed": place, "whereabouts": {"placed": place}});
    assert_eq!(
        toward(2, "request", &merged(group.clone(), &forged)),
        earlier
    );
    let mut forged = json!({"stage": earlier, "placed": {"cycle": "another", "task": earlier}});
    forged["model"] = json!("m");
    assert_eq!(toward(3, "request", &forged), later, "no group");
    // Whatever else is told of late counts as it arrives, as it always did.
    let mut malformed = group.clone();
    for value in [json!([]), json!(null), json!("two"), json!(2)] {
        malformed["group"] = value;
        assert_eq!(toward(4, "request", &malformed), later, "{malformed}");
    }
    let call = json!({"tool": "Read", "call": "c1"});
    for (kind, more) in [
        ("tool.start", &call),
        ("tool.end", &call),
        ("guard", &json!({"rule": "a-rule"})),
        ("turn.end", &json!({})),
        ("compaction", &json!({})),
    ] {
        let more = merged(group.clone(), more);
        assert_eq!(toward(5, kind, &more), later, "{kind}");
    }
    // A subagent's is none of the main agent's turn, and has no task of its own.
    let subagent = json!({"agent": {"id": "a1", "type": "Explore"}});
    assert_eq!(
        toward(6, "request", &merged(group.clone(), &subagent)),
        Value::Null
    );
    // Neither has the same session of another host, whatever the time it names.
    let other = merged(
        event(&yard, "request", 1, &group),
        &json!({"host": "codex"}),
    );
    post(&served, &[other]);
    let line = log(&yard, "codex~s1").pop().unwrap();
    assert_eq!(line["placed"]["task"], Value::Null, "{line}");
}
