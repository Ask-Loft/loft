//! What the page shows of a turn's usage: each model's share once, toward the session, the stage and the
//! task the turn's end finds.

use serde_json::{Value, json};
use software_plant::Clock;

use super::super::super::native::{BOTH, Client, Tool, merged};
use super::super::super::{open, reply, serves, stopped, told};
use super::super::{log, served};
use super::store::model;
use super::{MODEL, TOOK, ends, ends_on};
use crate::common::EPOCH;
use crate::common::served::{Served, log_of};
use crate::common::yard::events::tokens as spent;
use crate::common::yard::{BRANCH, Yard, block};
use crate::yard::assembly::started;

/// Has `client`'s session `s2` start and write `block` into the open Yard Log.
fn writes(yard: &Yard, client: Client, block: &Value) {
    reply(yard, &client.start(yard, "s2"));
    writes_more(yard, client, block);
}

/// Has the session, which has started, write `block`.
fn writes_more(yard: &Yard, client: Client, block: &Value) {
    let written = yard.write(
        "s2",
        &json!([block]).to_string(),
        &["--host", client.host()],
    );
    assert_eq!(written["outcome"], "written", "{written}");
}

/// Writes each of `tasks`, by its id and state, of `client`'s session `s2` into the Assembly's Yard Log.
fn tasks(yard: &Yard, client: Client, tasks: &[(&str, &str)]) {
    let blocks = tasks.iter().map(|(id, state)| {
        json!({"id": id, "kind": "task", "stage": "order", "title": id, "state": state,
            "assignee": {"host": client.host(), "session": "s2"}})
    });
    let written = yard.write("s1", &Value::from_iter(blocks).to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// Yard Log of the branch `yard` is on, as `page` gives it.
fn shown(yard: &Yard, page: &Served) -> Value {
    let read = yard.read("s1", &[]);
    log_of(yard, page, read["branch"].as_str().unwrap())
}

/// Has everything in `yard` happen `seconds` after its first write from now on.
fn at(yard: &mut Yard, seconds: u64) {
    yard.clock = Clock::fixed(EPOCH + seconds);
}

fn sums(yard: &Yard, page: &Served) -> Value {
    log_of(yard, page, BRANCH)["tokenSums"].clone()
}

#[test]
fn each_model_s_share_counts_once_toward_its_session_and_stage_without_the_turn_s_total() {
    for client in BOTH {
        let (yard, page) = served();
        let stage = json!({"id": "build", "kind": "stage", "title": "Build", "status": "active"});
        writes(&yard, client, &stage);
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let shares = [
            model(MODEL, TOOK, 1),
            model("another-model", [200, 50, 20, 6], 3),
        ];
        let stop = ends_on(client, &yard, "s2", "turn-one", &shares);
        reply(&yard, &stop);
        reply(&yard, &stop);
        let taken = log(&yard, client);
        assert_eq!(told(&taken).last().unwrap(), "turn.end");
        let sums = sums(&yard, &page);
        let whole = spent(204, 83, 20, 25);
        assert_eq!(sums["all"], whole, "{client:?} {sums}");
        assert_eq!(sums["partial"], false, "{sums}");
        let own = json!([{"stage": taken[0]["stage"], "agents": [], "tokens": whole}]);
        assert_eq!(sums["stages"], own, "{sums}");
        assert_eq!(sums["sessions"][0]["tokens"], whole, "{sums}");
        let models: Vec<_> = (sums["agents"].as_array().unwrap().iter())
            .map(|own| (own["model"].as_str().unwrap(), own["tokens"].clone()))
            .collect();
        let expected = match client {
            Client::Window => vec![(MODEL, whole)],
            Client::Terminal => vec![
                ("another-model", spent(130, 50, 20, 6)),
                (MODEL, spent(74, 33, 0, 19)),
            ],
        };
        assert_eq!(models, expected, "{sums}");
    }
}

#[test]
fn a_count_or_a_model_the_client_left_out_shows_as_unavailable_and_unknown() {
    let client = Client::Window;
    let (yard, page) = served();
    let stage = json!({"id": "build", "kind": "stage", "title": "Build", "status": "active"});
    writes(&yard, client, &stage);
    reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
    let stop = client.stop(&yard, "s2", "turn-one");
    let more = json!({"input_tokens": 107, "output_tokens": 19, "model": "auto"});
    reply(&yard, &merged(stop, &more));
    let sums = sums(&yard, &page);
    assert_eq!(sums["all"], json!({"output": 19}), "{sums}");
    assert_eq!(sums["partial"], true, "{sums}");
    assert_eq!(sums["agents"][0]["model"], "unknown", "{sums}");
}

#[test]
fn a_task_s_steps_hold_a_turn_s_tokens_once_with_its_calls_where_the_client_says_them() {
    for client in BOTH {
        let yard = started();
        tasks(&yard, client, &[("t1", "active")]);
        let page = Served::start(&yard, &[]);
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let reads = Tool::Reads("src/lib.rs");
        reply(&yard, &client.begins(&yard, "s2", "one", reads));
        reply(&yard, &client.ends(&yard, "s2", "one", reads, false));
        let two = [model(MODEL, [214, 66, 0, 38], 2)];
        let stop = ends_on(client, &yard, "s2", "turn-one", &two);
        reply(&yard, &stop);
        let log = shown(&yard, &page);
        let steps = &log["taskSteps"][0];
        let (tokens, requests, partial) = match client {
            Client::Window => (spent(148, 66, 0, 38), 0, json!(true)),
            Client::Terminal => (spent(148, 66, 0, 38), 2, json!(null)),
        };
        assert_eq!(steps["tokens"], tokens, "{client:?} {log}");
        assert_eq!(&steps["tokens"], &log["tokenSums"]["tasks"][0]["tokens"]);
        assert_eq!(steps["steps"].as_array().unwrap().len(), 1, "{steps}");
        for given in [steps, &steps["steps"][0], &steps["work"][0]] {
            assert_eq!(given["requests"], requests, "{client:?} {given}");
            assert_eq!(given["requestsPartial"], partial, "{client:?} {given}");
        }
    }
}

#[test]
fn a_turn_s_tokens_are_the_task_s_that_is_active_as_it_ends_whenever_they_reach_the_page() {
    for (client, delayed) in [
        (Client::Window, false),
        (Client::Window, true),
        (Client::Terminal, true),
    ] {
        let mut yard = started();
        stopped(&yard);
        let at_once = (!delayed).then(|| serves(&yard));
        tasks(&yard, client, &[("before", "active")]);
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        at(&mut yard, 10);
        tasks(&yard, client, &[("before", "done"), ("during", "active")]);
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        at(&mut yard, 20);
        // The next task is under way before the page server ever hears of the turn.
        tasks(&yard, client, &[("during", "done"), ("after", "active")]);
        let page = at_once.unwrap_or_else(|| serves(&yard));
        reply(&yard, &client.start(&yard, "s2"));
        let log = shown(&yard, &page);
        let own = json!([{"task": block(&log, "during")["key"], "tokens": spent(74, 33, 0, 19)}]);
        assert_eq!(log["tokenSums"]["tasks"], own, "{client:?} {delayed}");
        let [steps] = &log["taskSteps"].as_array().unwrap()[..] else {
            panic!("{log}");
        };
        assert_eq!(steps["tokens"], spent(74, 33, 0, 19), "{steps}");
    }
}

#[test]
fn a_turn_s_tokens_are_the_stage_s_that_is_active_as_it_ends_and_none_s_where_none_is() {
    let client = Client::Terminal;
    let stage =
        |id: &str, status: &str| json!({"id": id, "kind": "stage", "title": id, "status": status});
    for active in [true, false] {
        let mut yard = open();
        writes(&yard, client, &stage("before", "active"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        at(&mut yard, 10);
        writes_more(&yard, client, &stage("before", "done"));
        if active {
            writes_more(&yard, client, &stage("during", "active"));
        }
        reply(&yard, &ends(client, &yard, "s2", "turn-one", TOOK));
        at(&mut yard, 20);
        if active {
            writes_more(&yard, client, &stage("during", "done"));
        }
        writes_more(&yard, client, &stage("after", "active"));
        let page = serves(&yard);
        reply(&yard, &client.start(&yard, "s2"));
        let log = log_of(&yard, &page, BRANCH);
        let during = active.then(|| &block(&log, "during")["key"]);
        let of = log["tokenSums"]["stages"].as_array().unwrap();
        let toward: Vec<_> = of.iter().map(|sum| &sum["stage"]).collect();
        assert_eq!(toward, Vec::from_iter(during), "{}", log["tokenSums"]);
        assert_eq!(log["tokenSums"]["all"], spent(74, 33, 0, 19));
    }
}
