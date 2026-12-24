//! The model requests of a session, whose tokens the runtime tells no hook of and some runtimes keep in
//! `session-store.db` in Copilot's home: each request of a served turn reaches Yard once, before what it
//! led to and before the turn ends, and nothing else of that database does.

mod batches;
mod counts;
mod recovery;
mod refused;
mod replays;
mod scope;
pub mod store;
mod turns;

use serde_json::{Value, json};

use super::super::native::{CLIENTS, Client, all, moment, waiting};
use super::super::{HOOK, HOST, but, context, log};
use crate::common::Scratch;
use crate::common::served::{Served, free_port, log_of};
use crate::common::yard::events::tokens as spent;
use crate::common::yard::{BRANCH, Yard};
use crate::yard::grok_build::activity::served;
use crate::yard::grok_build::native::Tool;
use crate::yard::grok_build::{SECRET, keeps_none_of, state, state_path, together, told};
use store::{MODEL, Store};

const LIST: Tool = Tool::Runs("ls");

/// The client whose hooks a test sends that holds for both alike.
const CLI: Client = CLIENTS[0];

/// `hook` as the runtime sends it `millis` after the second `at`.
fn sent(hook: &Value, at: u8, millis: u16) -> Value {
    but(hook, "timestamp", moment(at, millis))
}

/// The requests among `events`.
fn requests(events: &[Value]) -> Vec<&Value> {
    let requests = events.iter().filter(|event| event["kind"] == "request");
    requests.collect()
}

/// The tokens of each request that waits for a page server.
fn tokens(yard: &Yard) -> Vec<Value> {
    let waiting = waiting(yard);
    let tokens = requests(&waiting).into_iter();
    tokens.map(|request| request["tokens"].clone()).collect()
}

/// A hook can be descheduled for longer than the store allows. Only explicit waits advance
/// its clock, so finding requests depends on the rows alone.
pub fn open() -> Yard {
    let mut yard = super::super::open();
    yard.clock = yard.clock.passing();
    yard
}

/// A repository with Yard Log open and no page server, whose session `s2` began its first turn.
fn begun() -> Yard {
    let yard = open();
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    yard
}

/// Ends the turn of session `s2` at the second `at`.
fn stops(yard: &Yard, at: u8) {
    all(yard, &[sent(&CLI.stop(yard, "s2"), at, 0)]);
}

/// Has a hook of session `s2`'s turn look for its requests at the second `at`.
fn looks(yard: &Yard, at: u8) {
    let call = format!("call-{at}");
    all(yard, &[sent(&CLI.begins(yard, "s2", &call, LIST), at, 0)]);
}

/// Sends `hook` as from a folder that Yard Client does not serve.
fn elsewhere(yard: &Yard, hook: &Value) {
    let outside = Scratch::empty();
    let outside = json!(outside.0.canonicalize().unwrap());
    all(yard, &[but(hook, "cwd", outside)]);
}

/// Has `yard`, whose page server the person stopped, served by one from now on.
fn serves(yard: &Yard) -> Served {
    std::fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
    // The page server must really wait between polls.
    let served = Served::start_with(
        yard,
        free_port(),
        &[(software_plant::clock::PASSING_ENV, "")],
        &[],
    );
    context(yard, &CLI.start(yard, "s2"));
    served
}

/// Has session `s2` forget its turns and the requests it told of, as an earlier `loft` never kept them.
fn forgets(yard: &Yard) {
    let mut kept = state(yard, HOST, "s2");
    assert!(kept.as_object_mut().unwrap().remove("usage").is_some());
    std::fs::write(state_path(yard, HOST, "s2"), kept.to_string()).unwrap();
}

/// What each request among `events` put out.
fn outputs(events: &[Value]) -> Vec<i64> {
    let requests = requests(events).into_iter();
    requests
        .map(|request| request["tokens"]["output"].as_i64().unwrap())
        .collect()
}

#[test]
fn each_request_of_a_turn_is_told_of_once_before_the_call_it_asked_for_and_before_the_turn_ends() {
    for client in CLIENTS {
        let yard = open();
        let store = Store::new(&yard);
        all(&yard, &[client.prompt(&yard, "s2", 1, SECRET)]);
        store.made(0, &moment(2, 0), [43754, 29135, 14616, 196]);
        let begins = client.begins(&yard, "s2", "one", LIST);
        let ran = client.ran(&yard, "s2", ("one", LIST), &json!({}));
        all(&yard, &[sent(&begins, 2, 2), sent(&ran, 2, 100)]);
        store.made(0, &moment(3, 406), [107, 33, 0, 19]);
        let stop = sent(&client.stop(&yard, "s2"), 3, 408);
        all(&yard, &[stop.clone(), stop]);
        let events = waiting(&yard);
        let whole = [
            "turn.start",
            "request",
            "tool.start one",
            "tool.end one",
            "request",
            "turn.end",
        ];
        assert_eq!(told(&events), whole, "{client:?}");
        let [first, last] = requests(&events)[..] else {
            panic!("{events:?}");
        };
        assert_eq!(first["tokens"], spent(3, 29135, 14616, 196));
        assert_eq!(last["tokens"], spent(74, 33, 0, 19));
        for (request, at) in [(first, 2), (last, 3)] {
            assert_eq!(request["at"], moment(at, 0).replace(".000", ""));
            assert_eq!(request["model"], MODEL);
            assert_eq!(request["turn"], moment(1, 0));
            assert_eq!(
                (&request["host"], &request["session"]),
                (&json!(HOST), &json!("s2"))
            );
            for unsaid in ["agent", "tools", "usageSource", "others", "provider"] {
                assert!(request.get(unsaid).is_none(), "{request}");
            }
        }
        keeps_none_of(&yard, &[SECRET]);
    }
}

#[test]
fn a_session_s_requests_count_on_the_page_toward_its_stage_and_each_model() {
    let (mut yard, page) = served();
    yard.clock = yard.clock.passing();
    let batch = json!([{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]);
    let written = yard.write("s2", &batch.to_string(), &["--host", HOST]);
    assert_eq!(written["outcome"], "written", "{written}");
    let store = Store::new(&yard);
    context(&yard, &CLI.start(&yard, "s2"));
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    store.made(0, &moment(2, 0), [107, 33, 0, 19]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 2, 2)]);
    store.made(0, &moment(3, 0), [200, 50, 20, 6]);
    store.row(&[
        ("model", store::text("another-model")),
        ("created_at", store::text(&moment(3, 1))),
    ]);
    stops(&yard, 4);
    let taken = log(&yard, "s2");
    assert_eq!(told(&taken).last().unwrap(), "turn.end");
    let stage = &taken[0]["stage"];
    assert!(stage.is_string(), "{taken:?}");
    let sums = &log_of(&yard, &page, BRANCH)["tokenSums"];
    let whole = spent(278, 116, 20, 44);
    assert_eq!(sums["all"], whole, "{sums}");
    let own = json!([{"stage": stage, "agents": [], "tokens": whole}]);
    assert_eq!(sums["stages"], own, "{sums}");
    let models = sums["agents"].as_array().unwrap().iter();
    let models: Vec<_> = models.map(|own| (&own["model"], &own["tokens"])).collect();
    let (one, other) = (spent(204, 83, 20, 25), spent(74, 33, 0, 19));
    let whole = [(&json!(MODEL), &one), (&json!("another-model"), &other)];
    assert_eq!(models, whole, "{sums}");
}

#[test]
fn hooks_that_run_at_once_and_a_session_that_goes_on_later_count_a_request_once() {
    // These hooks contend for the session lock, so their waits must take real time.
    let yard = super::super::open();
    let store = Store::new(&yard);
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    let counts: Vec<[i64; 4]> = (1..=8).map(|output| [100, 0, 0, output]).collect();
    let mut hooks = Vec::new();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    for (made, call) in counts.iter().zip(names) {
        store.made(0, &moment(2, 0), *made);
        let begins = sent(&CLI.begins(&yard, "s2", call, LIST), 3, 0);
        hooks.extend([begins.clone(), begins]);
    }
    // Race two distinct calls and their duplicates at a time. All eight requests are
    // present from the first race, without sixteen hooks queuing for a single lock.
    for group in hooks.chunks(4) {
        together(&HOOK, &yard, group);
    }
    let events = waiting(&yard);
    let mut calls: Vec<_> = events
        .iter()
        .filter(|event| event["kind"] == "tool.start")
        .map(|event| event["call"].as_str())
        .collect();
    calls.sort_unstable();
    assert_eq!(calls, names.map(Some));
    let once: Vec<Value> = (1..=8).map(|output| spent(100, 0, 0, output)).collect();
    assert_eq!(tokens(&yard), once);
    // What was counted is known to a hook of the session after it was resumed, and to its next turn.
    all(
        &yard,
        &[sent(&CLI.ran(&yard, "s2", ("a", LIST), &json!({})), 4, 0)],
    );
    context(&yard, &but(&CLI.start(&yard, "s2"), "source", "resume"));
    stops(&yard, 5);
    all(&yard, &[CLI.prompt(&yard, "s2", 6, "Go on")]);
    stops(&yard, 7);
    assert_eq!(tokens(&yard), once);
}

#[test]
fn a_turn_told_of_again_after_it_ended_counts_none_of_its_requests_again() {
    let yard = open();
    let store = Store::new(&yard);
    let turn = |at| {
        let prompt = CLI.prompt(&yard, "s2", at, "Go on");
        [prompt, sent(&CLI.stop(&yard, "s2"), at + 2, 0)]
    };
    for (index, at, output) in [(0, 1, 2), (1, 4, 5)] {
        let [prompt, stop] = turn(at);
        all(&yard, &[prompt]);
        store.made(index, &moment(at + 1, 0), [100, 0, 0, output]);
        all(&yard, &[stop]);
        // The turn just ended, whose number is known.
        all(&yard, &turn(at));
    }
    // One before the last, whose number no longer is.
    all(&yard, &turn(1));
    assert_eq!(tokens(&yard), [spent(100, 0, 0, 2), spent(100, 0, 0, 5)]);
}

#[test]
fn a_request_whose_receipt_was_lost_is_posted_again_as_it_was_and_kept_once() {
    let yard = begun();
    let store = Store::new(&yard);
    store.made(0, &moment(2, 0), [107, 33, 0, 19]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 2, 2)]);
    let kept = state(&yard, HOST, "s2");
    let _served = serves(&yard);
    let first = log(&yard, "s2");
    assert_eq!(told(&first), ["turn.start", "request", "tool.start one"]);
    let mut lost = state(&yard, HOST, "s2");
    lost["in_flight"] = kept["events"].clone();
    std::fs::write(state_path(&yard, HOST, "s2"), lost.to_string()).unwrap();
    stops(&yard, 3);
    let after = log(&yard, "s2");
    assert_eq!(after[..3], first[..], "kept once, as it was");
    assert_eq!(told(&after[3..]), ["turn.end"]);
    assert_eq!(waiting(&yard), Vec::<Value>::new());
}

#[test]
fn a_session_an_earlier_loft_kept_goes_on_with_the_requests_of_its_turn() {
    let yard = begun();
    forgets(&yard);
    Store::new(&yard).made(0, &moment(2, 0), [107, 33, 0, 19]);
    stops(&yard, 3);
    assert_eq!(tokens(&yard), [spent(74, 33, 0, 19)]);
}
