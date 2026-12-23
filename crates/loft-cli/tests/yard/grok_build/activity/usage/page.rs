//! What the page shows of a turn's usage: each model's share once, toward the session, the stage and the
//! task the turn's end finds.

use serde_json::{Value, json};

use super::super::super::native::{BOTH, Client, Tool, merged};
use super::super::super::{reply, told};
use super::super::{log, served};
use super::store::model;
use super::{MODEL, TOOK, ends_on};
use crate::common::served::{Served, log_of};
use crate::common::yard::events::tokens as spent;
use crate::common::yard::{BRANCH, Yard};
use crate::yard::assembly::started;

/// Has `client`'s session `s2` start and write `block` into the open Yard Log.
fn writes(yard: &Yard, client: Client, block: &Value) {
    reply(yard, &client.start(yard, "s2"));
    let written = yard.write(
        "s2",
        &json!([block]).to_string(),
        &["--host", client.host()],
    );
    assert_eq!(written["outcome"], "written", "{written}");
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
        let task = json!([{"id": "t1", "kind": "task", "stage": "order", "title": "t1",
            "state": "active", "assignee": {"host": client.host(), "session": "s2"}}]);
        let written = yard.write("s1", &task.to_string(), &[]);
        assert_eq!(written["outcome"], "written", "{written}");
        let page = Served::start(&yard, &[]);
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let reads = Tool::Reads("src/lib.rs");
        reply(&yard, &client.begins(&yard, "s2", "one", reads));
        reply(&yard, &client.ends(&yard, "s2", "one", reads, false));
        let two = [model(MODEL, [214, 66, 0, 38], 2)];
        let stop = ends_on(client, &yard, "s2", "turn-one", &two);
        reply(&yard, &stop);
        let read = yard.read("s1", &[]);
        let log = log_of(&yard, &page, read["branch"].as_str().unwrap());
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
