//! Events that reach the page server long after they were made, as an adapter's do that could not
//! post them: each counts toward where its agent stood when it was made, by Yard Log's own records,
//! in every file its session keeps, and toward where the agent stands on arrival only where a merge
//! keeps those records from telling.

use std::fs;

use serde_json::{Value, json};
use software_plant::Clock;
use yardlog::codec::ROOT;

use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::yard::events::{
    described, event, log, merged, post, session_file, started, tokens,
};
use crate::common::yard::{ASK, BRANCH, Yard, block};
use crate::yard::assembly::{self, approve, assembly, gated, moving};
use crate::yard::serve::costs::{request, served, totals};

/// Yard's clock at second `second` of 10:00, the minute the events of a test are made in.
fn at(yard: &mut Yard, second: u64) {
    yard.clock = Clock::fixed(EPOCH + 36_000 + second);
}

/// The key of the block or the stage `id`.
fn key(yard: &Yard, id: &str) -> String {
    let read = yard.read("s1", &[]);
    let stages = read["stages"].as_array().unwrap();
    let stage = stages.iter().find(|stage| stage["id"] == id);
    let found = stage.unwrap_or_else(|| block(&read, id));
    found["key"].as_str().unwrap().to_owned()
}

/// The task `id` of the stage `of` in the state `state`.
fn task(id: &str, of: &str, state: &str) -> String {
    json!([{"id": id, "kind": "task", "stage": of, "title": id, "state": state}]).to_string()
}

/// The stage `id` with `status`.
fn stage(id: &str, status: &str) -> Value {
    json!({"id": id, "kind": "stage", "title": id, "status": status})
}

/// Where the event of `told`, the last its session's log holds, counts.
fn counted(yard: &Yard, served: &Served, told: Value) -> Value {
    let kind = told["kind"].clone();
    let posted = post(served, &[told]);
    assert_eq!(posted["recorded"], 1, "{posted}");
    let line = log(yard, "s1").pop().unwrap();
    assert_eq!(line["kind"], kind, "{line}");
    json!({"stage": line["stage"], "open": line["submissions"], "placed": line["placed"]})
}

#[test]
fn a_late_event_counts_toward_the_stage_cycle_task_round_and_submissions_an_event_on_time_did() {
    let mut yard = assembly::started();
    let served = served(&yard);
    let mut on_time = Vec::new();
    let mut make = |yard: &Yard, second: u32| {
        let made = request(yard, second, &json!({}));
        on_time.push((second, counted(yard, &served, made)));
    };
    make(&yard, 5);
    at(&mut yard, 10);
    yard.write("s1", &task("one", "order", "active"), &[]);
    make(&yard, 15);
    at(&mut yard, 20);
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    make(&yard, 25);
    at(&mut yard, 30);
    approve(&yard, "intent");
    yard.write("s1", &task("one", "order", "done"), &[]);
    yard.write("s1", &moving("order", "specify"), &[]);
    make(&yard, 35);
    at(&mut yard, 40);
    yard.write("s1", &task("two", "specify", "active"), &[]);
    make(&yard, 45);

    // The agent stood in five places, each of them another in more than one way.
    let [order, specify] = ["order", "specify"].map(|id| key(&yard, id));
    let [one, two] = ["one", "two"].map(|id| key(&yard, id));
    let stages: Vec<_> = on_time.iter().map(|(_, told)| &told["stage"]).collect();
    assert_eq!(stages, [&order, &order, &order, &specify, &specify]);
    let placed = |field: &str| -> Vec<Value> {
        let told = on_time.iter().map(|(_, told)| &told["placed"][field]);
        told.cloned().collect()
    };
    let none = Value::Null;
    assert_eq!(
        placed("task"),
        [&none, &json!(one), &json!(one), &none, &json!(two)].map(Clone::clone)
    );
    let cycles = placed("cycle");
    assert_eq!(cycles[0], cycles[2]);
    assert_ne!(cycles[2], cycles[3]);
    assert_eq!(cycles[3], assembly(&yard)["cycle"]);
    let open: Vec<_> = on_time
        .iter()
        .map(|(_, told)| told["open"].as_array().unwrap().len())
        .collect();
    assert_eq!(open, [0, 0, 1, 0, 0]);

    // The same events, now that the last of those changes is made, in one batch and one by one.
    for (second, told) in &on_time {
        let late = request(&yard, *second, &json!({}));
        assert_eq!(&counted(&yard, &served, late), told, "{second}");
    }
    let batch: Vec<Value> = on_time
        .iter()
        .map(|(second, _)| request(&yard, *second, &json!({})))
        .collect();
    assert_eq!(post(&served, &batch)["recorded"], 5);
    let lines = log(&yard, "s1");
    for (line, (second, told)) in lines[lines.len() - 5..].iter().zip(&on_time) {
        assert_eq!(line["stage"], told["stage"], "{second}");
        assert_eq!(line["placed"], told["placed"], "{second}");
        assert_eq!(line["submissions"], told["open"], "{second}");
    }
    // Each place was counted three times, on time, late alone and late in a batch.
    let text = totals(&yard);
    for (field, key, input) in [
        ("stage", &order, 9),
        ("stage", &specify, 6),
        ("task", &one, 6),
        ("task", &two, 3),
    ] {
        let sum = format!("  - {field}: {key}\n    input: {input}\n");
        assert!(text.contains(&sum), "{sum}{text}");
    }
}

#[test]
fn a_late_event_of_any_kind_and_agent_counts_where_that_agent_stood() {
    let mut yard = assembly::started();
    let served = served(&yard);
    yard.write("s1", &task("earlier", "order", "active"), &[]);
    at(&mut yard, 10);
    yard.write("s1", &task("earlier", "order", "done"), &[]);
    yard.write("s1", &task("later", "order", "active"), &[]);
    let [earlier, later] = ["earlier", "later"].map(|id| key(&yard, id));
    let toward = |second: u32, kind: &str, more: &Value| {
        let told = counted(&yard, &served, event(&yard, kind, second, more));
        told["placed"]["task"].clone()
    };
    let took = json!({"model": "m", "tokens": tokens(1, 0, 0, 0)});
    let group = merged(took.clone(), &json!({"group": {"calls": 2}}));
    let malformed = merged(took.clone(), &json!({"group": "two"}));
    let call = json!({"tool": "Read", "call": "c1"});
    let programs = json!({"programs": ["ls"]});
    for (kind, more) in [
        ("request", &took),
        ("request", &group),
        ("request", &malformed),
        ("tool.start", &call),
        ("tool.end", &call),
        ("guard", &json!({"rule": "a-rule", "response": "warned"})),
        ("shell", &programs),
        ("turn.start", &json!({})),
        ("turn.end", &json!({})),
        ("compaction", &json!({})),
    ] {
        assert_eq!(toward(1, kind, more), earlier, "{kind}");
        // One of the very second of the change is as the change left it, and a later one as things stand.
        assert_eq!(toward(10, kind, more), later, "{kind}");
        assert_eq!(toward(20, kind, more), later, "{kind}");
    }
    // A subagent has no task of its own, and the same session of another host is another's.
    let subagent = json!({"agent": {"id": "a1", "type": "Explore"}});
    assert_eq!(
        toward(2, "request", &merged(took.clone(), &subagent)),
        Value::Null
    );
    let other = merged(event(&yard, "request", 2, &took), &json!({"host": "codex"}));
    post(&served, &[other]);
    let line = log(&yard, "codex~s1").pop().unwrap();
    assert_eq!(line["placed"]["task"], Value::Null, "{line}");
}

#[test]
fn what_an_event_says_of_its_place_is_never_asked_for_yard_log_alone_says_it() {
    let mut yard = assembly::started();
    let served = served(&yard);
    yard.write("s1", &task("earlier", "order", "active"), &[]);
    at(&mut yard, 10);
    yard.write("s1", &task("earlier", "order", "done"), &[]);
    yard.write("s1", &task("later", "order", "active"), &[]);
    let [order, earlier, later] = ["order", "earlier", "later"].map(|id| key(&yard, id));
    for (second, own, forged) in [(1, &earlier, &later), (20, &later, &earlier)] {
        let place = json!({"cycle": "another", "task": forged});
        let says = json!({"stage": forged, "placed": place, "whereabouts": {"placed": place}});
        let told = counted(&yard, &served, request(&yard, second, &says));
        assert_eq!(told["placed"]["task"], **own, "{told}");
        assert_eq!(told["stage"], order, "{told}");
    }
}

/// A turn of the main agent with a subagent's run, a run of `loft`, a call that reads the
/// specification and a request of each of the two agents.
fn a_turn(yard: &Yard) -> Vec<Value> {
    let sub = json!({"agent": {"id": "a1", "type": "Explore"}});
    let took = json!({"model": "m", "tokens": tokens(1, 1, 1, 1)});
    let run = json!({"tool": "Bash", "call": "b1", "loft": ["check"]});
    vec![
        described(yard, true),
        event(yard, "subagent.start", 1, &sub),
        started(yard, "c1", 2, &json!({"reads": ["spec"]})),
        started(yard, "c2", 3, &merged(json!({"reads": ["code"]}), &sub)),
        event(yard, "tool.start", 4, &run),
        event(yard, "tool.end", 5, &run),
        event(yard, "request", 6, &took),
        event(yard, "request", 7, &merged(took.clone(), &sub)),
        event(yard, "subagent.end", 8, &sub),
        event(yard, "turn.end", 9, &json!({})),
    ]
}

#[test]
fn a_late_turn_leaves_the_session_s_totals_activity_and_consultation_as_one_on_time_does() {
    let file_of = |is_late: bool| {
        let mut yard = Yard::new();
        yard.write("s1", &json!([stage("during", "active")]).to_string(), &[]);
        let served = served(&yard);
        if !is_late {
            post(&served, &a_turn(&yard));
        }
        at(&mut yard, 30);
        let next = json!([stage("during", "done"), stage("after", "active")]);
        yard.write("s1", &next.to_string(), &[]);
        if is_late {
            post(&served, &a_turn(&yard));
        }
        let [during, after] = ["during", "after"].map(|id| key(&yard, id));
        ["tokens", "activity", "consultation"].map(|folder| {
            let text = session_file(&yard, folder, "s1").unwrap();
            assert!(text.contains(&during), "{folder} {text}");
            assert!(!text.contains(&after), "{folder} {text}");
            text.replace(&during, "during")
        })
    };
    assert_eq!(file_of(true), file_of(false));
}

#[test]
fn an_event_made_before_yard_log_was_opened_counts_toward_no_stage_and_no_submission() {
    let mut yard = Yard::new();
    at(&mut yard, 10);
    yard.write("s1", ASK, &["--send"]);
    let served = served(&yard);
    let none = json!({"stage": null, "open": [], "placed": null});
    assert_eq!(counted(&yard, &served, request(&yard, 9, &json!({}))), none);
    let shape = key(&yard, "shape");
    let told = counted(&yard, &served, request(&yard, 11, &json!({})));
    assert_eq!(told["stage"], shape, "{told}");
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("noStage:\n  input: 1\n"), "{text}");
    assert!(
        text.contains(&format!("  - stage: {shape}\n    input: 1\n")),
        "{text}"
    );

    // An Assembly's first cycle begins with it.
    let yard = assembly::started();
    let served = self::served(&yard);
    let mut early = request(&yard, 9, &json!({}));
    early["at"] = json!("2025-12-31T23:59:59Z");
    assert_eq!(counted(&yard, &served, early), none);
}

#[test]
fn an_event_that_arrives_once_yard_log_is_closed_is_kept_nowhere_though_it_was_made_before() {
    let mut yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let served = served(&yard);
    post(&served, &[request(&yard, 5, &json!({}))]);
    at(&mut yard, 10);
    let kept = [log(&yard, "s1"), vec![json!(totals(&yard))]];
    yard.run(&["close", "--session", "s1"]);
    let posted = post(&served, &[request(&yard, 6, &json!({}))]);
    assert_eq!(posted["skipped"], 1, "{posted}");
    assert_eq!([log(&yard, "s1"), vec![json!(totals(&yard))]], kept);
}

#[test]
fn a_late_event_counts_where_its_agent_stands_on_arrival_where_a_merge_keeps_the_past_from_telling()
{
    let mut yard = Yard::new();
    yard.write("s1", &json!([stage("before", "active")]).to_string(), &[]);
    at(&mut yard, 10);
    let next = json!([stage("before", "done"), stage("after", "active")]);
    yard.write("s1", &next.to_string(), &[]);
    let served = served(&yard);
    let [before, after] = ["before", "after"].map(|id| key(&yard, id));
    let toward = || counted(&yard, &served, request(&yard, 5, &json!({})))["stage"].clone();
    assert_eq!(toward(), before);
    // What a merge brought has times of its own, earlier than when it came.
    let root = yard.folder(BRANCH).join(ROOT);
    let text = fs::read_to_string(&root).unwrap();
    fs::write(
        &root,
        text.replacen("\nstages:\n", "\nunsettledSince: 1\nstages:\n", 1),
    )
    .unwrap();
    assert_eq!(toward(), after);
}
