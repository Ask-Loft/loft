//! What a turn of the Terminal UI is told to have taken where its `usage.json` leaves counts out: all that the
//! turn and its models prove, and nothing that they contradict.

use serde_json::{Value, json};

use super::super::super::native::{Client, merged};
use super::super::super::{begun, queued, reply, requests, told};
use super::store::Store;
use crate::common::yard::Yard;

const TERMINAL: Client = Client::Terminal;

/// The tokens, the calls and the model of each group that a new turn of the session in `yard` leaves, of which
/// its file says `saved`.
fn shares(yard: &Yard, saved: &Value) -> Vec<(Value, Value, Value)> {
    let before = queued(yard, TERMINAL.host(), "s2").len();
    let id = format!("turn-{before}");
    reply(yard, &TERMINAL.prompt(yard, "s2", &id));
    Store::of(yard, "s2").saves(&[merged(saved.clone(), &json!({ "turnId": id }))]);
    reply(yard, &TERMINAL.stop(yard, "s2", &id));
    let events = queued(yard, TERMINAL.host(), "s2");
    assert_eq!(told(&events).last().unwrap(), "turn.end", "{saved}");
    let groups = requests(&events[before..]).into_iter();
    groups
        .map(|group| {
            let calls = group["group"]["calls"].clone();
            (group["tokens"].clone(), calls, group["model"].clone())
        })
        .collect()
}

#[test]
fn an_incomplete_model_breakdown_cannot_lower_a_known_total() {
    let yard = begun(TERMINAL);
    let one = json!({"outputTokens": 40, "modelCalls": 1});
    let many: serde_json::Map<_, _> = (0..65)
        .map(|at| {
            (
                format!("m{at}"),
                json!({"outputTokens": 2, "modelCalls": 1}),
            )
        })
        .collect();
    for (whole, models, tokens, calls) in [
        // A model of which nothing is said, or not all that the turn says.
        (
            json!({"outputTokens": 100}),
            json!({"one": one, "two": {}}),
            json!({"output": 100}),
            json!(null),
        ),
        (
            json!({"outputTokens": 100}),
            json!({"one": one, "two": null}),
            json!({"output": 100}),
            json!(null),
        ),
        (
            json!({"outputTokens": 100, "modelCalls": 3}),
            json!({"one": one, "two": {"outputTokens": 60}}),
            json!({"output": 100}),
            json!(3),
        ),
        // What the turn leaves out and each model gives is known all the same.
        (
            json!({"outputTokens": 100}),
            json!({"one": one, "two": {"modelCalls": 2}}),
            json!({"output": 100}),
            json!(3),
        ),
        // The turn's total says that the reasoning lies beside the output, and no model's does.
        (
            json!({"inputTokens": 10, "outputTokens": 20, "reasoningTokens": 5, "totalTokens": 35}),
            json!({"one": {"inputTokens": 10, "outputTokens": 20, "reasoningTokens": 5}}),
            json!({"output": 25}),
            json!(null),
        ),
        // More models than a turn is told to have run on.
        (
            json!({"outputTokens": 130}),
            json!(many),
            json!({"output": 130}),
            json!(65),
        ),
    ] {
        let saved = merged(whole, &json!({"modelUsage": models}));
        assert_eq!(
            shares(&yard, &saved),
            [(tokens, calls, json!(null))],
            "{saved}"
        );
    }
}

#[test]
fn a_model_of_which_nothing_is_said_leaves_the_sum_partial_where_the_turn_gives_none() {
    let yard = begun(TERMINAL);
    let saved =
        json!({"modelUsage": {"one": {"outputTokens": 40}, "two": {}, "three": {"modelCalls": 0}}});
    let of = |tokens: Value, model: &str| (tokens, json!(null), json!(model));
    let told = [of(json!({"output": 40}), "one"), of(json!({}), "two")];
    assert_eq!(shares(&yard, &saved), told);
    // Nothing is told of where no model says anything.
    for models in [
        json!({"one": {}}),
        json!({"one": {"outputTokens": 0}, "two": {}}),
    ] {
        assert_eq!(shares(&yard, &json!({ "modelUsage": models })), []);
    }
}

#[test]
fn a_count_that_is_left_out_is_no_less_than_the_others_prove() {
    let yard = begun(TERMINAL);
    let nothing = |saved: Value| assert_eq!(shares(&yard, &saved), [], "{saved}");
    // Below what the output, the reasoning or the cache alone come to.
    nothing(json!({"outputTokens": 19, "totalTokens": 5}));
    nothing(json!({"reasoningTokens": 19, "totalTokens": 5}));
    nothing(json!({"inputTokens": 107, "totalTokens": 106}));
    nothing(json!({"cachedReadTokens": 60, "cacheCreationTokens": 50, "totalTokens": 109}));
    nothing(json!({"cachedReadTokens": 60, "outputTokens": 50, "totalTokens": 109}));
    nothing(json!({"inputTokens": 50, "cachedReadTokens": 60}));
    // More reasoning than the output that would hold it.
    nothing(json!({"inputTokens": 10, "outputTokens": 5, "reasoningTokens": 9, "totalTokens": 15}));
    // Below what its models come to, though one of them leaves the count out.
    let two = |whole: Value, one: Value, two: Value| {
        nothing(merged(
            whole,
            &json!({"modelUsage": {"one": one, "two": two}}),
        ));
    };
    two(
        json!({"outputTokens": 30}),
        json!({"outputTokens": 40}),
        json!({}),
    );
    two(
        json!({"inputTokens": 30}),
        json!({"cachedReadTokens": 40}),
        json!({}),
    );
    two(
        json!({"totalTokens": 30}),
        json!({"outputTokens": 20}),
        json!({"cachedReadTokens": 20}),
    );
    two(
        json!({"modelCalls": 1}),
        json!({"outputTokens": 20}),
        json!({"outputTokens": 20}),
    );
    two(
        json!({"modelCalls": 3}),
        json!({"modelCalls": 4}),
        json!({}),
    );
    // At the least it can be, a total is one all the same.
    let least = json!({"cachedReadTokens": 60, "outputTokens": 50, "totalTokens": 110});
    let told = (
        json!({"cacheRead": 60, "output": 50}),
        json!(null),
        json!(null),
    );
    assert_eq!(shares(&yard, &least), [told]);
}

#[test]
fn a_positive_call_count_survives_without_token_counts() {
    let yard = begun(TERMINAL);
    let models = json!({"one": {"outputTokens": 40, "modelCalls": 1}, "two": {"modelCalls": 2}});
    let two = (json!({}), json!(2), json!("two"));
    let one = (json!({"output": 40}), json!(1), json!("one"));
    let saved = json!({"modelCalls": 3, "modelUsage": models});
    assert_eq!(shares(&yard, &saved), [one, two]);
    assert_eq!(
        shares(&yard, &json!({"modelCalls": 2})),
        [(json!({}), json!(2), json!(null))]
    );
    assert_eq!(shares(&yard, &json!({"modelCalls": 0})), []);
}
