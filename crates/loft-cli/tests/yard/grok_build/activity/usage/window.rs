//! The counts the Agents Window gives a `stop`: which of them are taken, and which model they are of.

use serde_json::{Value, json};

use super::super::super::native::{Client, merged};
use super::super::super::{begun, queued, reply, requests, stopped, told};
use super::{TOOK, all, counts, ends, one, prompted, waiting};
use crate::common::yard::Yard;

const WINDOW: Client = Client::Window;

/// What a new turn of the session in `yard` is told to have taken once it ends with `more` fields in its
/// stop: none where nothing of it is.
fn ended(yard: &Yard, more: &Value) -> Option<Value> {
    let before = queued(yard, WINDOW.host(), "s2").len();
    let turn = format!("turn-{before}");
    reply(yard, &WINDOW.prompt(yard, "s2", &turn));
    let stop = merged(WINDOW.stop(yard, "s2", &turn), more);
    assert_eq!(reply(yard, &stop), json!({}), "{more}");
    let events = queued(yard, WINDOW.host(), "s2");
    let own = &events[before..];
    let ends = [&told(own)[0], told(own).last().unwrap()].map(String::to_owned);
    assert_eq!(ends, ["turn.start", "turn.end"], "{more}");
    let groups = requests(own);
    assert!(groups.len() < 2, "{groups:?}");
    groups.first().map(|group| (*group).clone())
}

/// `stop` fields with [`TOOK`] but for `field`, which is `value`.
fn but(field: &str, value: &Value) -> Value {
    merged(counts(TOOK), &json!({ field: value }))
}

#[test]
fn the_answer_s_snapshot_of_the_counts_is_never_told_of_beside_the_stop_s() {
    let yard = prompted(WINDOW);
    let stop = merged(WINDOW.stop(&yard, "s2", "turn-one"), &counts(TOOK));
    let answer = json!({"hook_event_name": "afterAgentResponse", "text": "SECRET"});
    let answer = merged(stop.clone(), &answer);
    assert_eq!(reply(&yard, &answer), json!({}));
    assert_eq!(waiting(&yard, WINDOW), []);
    reply(&yard, &stop);
    reply(&yard, &answer);
    assert_eq!(waiting(&yard, WINDOW), one("turn-one"));
}

#[test]
fn a_conversation_s_first_turn_counts_where_its_start_comes_before_its_prompt_and_not_after() {
    // A live window sends the two in either order.
    for (start_first, turns, usage) in [
        (
            true,
            vec!["turn.start", "request", "turn.end"],
            one("turn-one"),
        ),
        (false, vec!["turn.end"], Vec::new()),
    ] {
        let yard = Yard::opted_in();
        stopped(&yard);
        let start = WINDOW.start(&yard, "s2");
        let prompt = WINDOW.prompt(&yard, "s2", "turn-one");
        let first = if start_first {
            [start, prompt]
        } else {
            [prompt, start]
        };
        all(&yard, &first);
        reply(&yard, &ends(WINDOW, &yard, "s2", "turn-one", TOOK));
        let events = queued(&yard, WINDOW.host(), "s2");
        assert_eq!(told(&events), turns, "{start_first}");
        assert_eq!(waiting(&yard, WINDOW), usage, "{start_first}");
        // The next turn counts all the same.
        reply(&yard, &WINDOW.prompt(&yard, "s2", "turn-two"));
        reply(&yard, &ends(WINDOW, &yard, "s2", "turn-two", TOOK));
        let whole = [usage, one("turn-two")].concat();
        assert_eq!(waiting(&yard, WINDOW), whole, "{start_first}");
    }
}

#[test]
fn fresh_input_leaves_out_what_the_cache_held_and_a_count_not_given_stays_unavailable() {
    let yard = begun(WINDOW);
    for (more, expected) in [
        (
            counts([43754, 29135, 14616, 196]),
            json!({"input": 3, "cacheRead": 29135, "cacheWrite": 14616, "output": 196}),
        ),
        (
            counts([100, 0, 0, 5]),
            json!({"input": 100, "cacheRead": 0, "cacheWrite": 0, "output": 5}),
        ),
        // Without both cache counts nothing says how much of the input was fresh.
        (
            json!({"input_tokens": 107, "cache_read_tokens": 33, "output_tokens": 19}),
            json!({"cacheRead": 33, "output": 19}),
        ),
        (
            json!({"input_tokens": 107, "output_tokens": 19}),
            json!({"output": 19}),
        ),
        (
            but("output_tokens", &json!(null)),
            json!({"input": 74, "cacheRead": 33, "cacheWrite": 0}),
        ),
        (json!({"cache_read_tokens": 33}), json!({"cacheRead": 33})),
    ] {
        assert_eq!(ended(&yard, &more).unwrap()["tokens"], expected, "{more}");
    }
}

#[test]
fn a_count_that_is_none_or_contradicts_another_adds_nothing_and_leaves_the_others() {
    let yard = begun(WINDOW);
    let bad = [
        json!(-1),
        json!(1.5),
        json!(107.0),
        json!("107"),
        json!(true),
        json!([107]),
        json!(9_007_199_254_740_992_u64),
        json!(1e300),
    ];
    for value in bad {
        for (field, expected) in [
            (
                "input_tokens",
                json!({"cacheRead": 33, "cacheWrite": 0, "output": 19}),
            ),
            ("cache_read_tokens", json!({"cacheWrite": 0, "output": 19})),
            ("cache_write_tokens", json!({"cacheRead": 33, "output": 19})),
            (
                "output_tokens",
                json!({"input": 74, "cacheRead": 33, "cacheWrite": 0}),
            ),
        ] {
            let more = but(field, &value);
            assert_eq!(ended(&yard, &more).unwrap()["tokens"], expected, "{more}");
        }
    }
    // More of the input was cached than there was: which of the three is wrong nothing says.
    for more in [
        counts([32, 33, 0, 19]),
        counts([40, 33, 8, 19]),
        json!({"input_tokens": 32, "cache_read_tokens": 33, "output_tokens": 19}),
    ] {
        assert_eq!(
            ended(&yard, &more).unwrap()["tokens"],
            json!({"output": 19}),
            "{more}"
        );
    }
}

#[test]
fn a_stop_that_counts_nothing_tells_of_no_group() {
    let yard = begun(WINDOW);
    for more in [
        json!({}),
        counts([0, 0, 0, 0]),
        json!({"input_tokens": null, "output_tokens": null}),
        json!({"input_tokens": -1, "output_tokens": "19"}),
        json!({"inputTokens": 107, "outputTokens": 19}),
    ] {
        assert_eq!(ended(&yard, &more), None, "{more}");
    }
}

#[test]
fn a_model_the_client_does_not_name_for_certain_is_left_out_and_its_tokens_are_not() {
    let yard = begun(WINDOW);
    let long = "m".repeat(129);
    for (model, id, expected) in [
        (json!("a-model"), json!(null), Some("a-model")),
        (json!("shown"), json!("a-model"), Some("a-model")),
        (json!("a-model"), json!("default"), Some("a-model")),
        (json!("auto"), json!("a-model"), Some("a-model")),
        (json!("auto"), json!("Auto"), None),
        (json!(""), json!("default"), None),
        (json!("unknown"), json!(null), None),
        (json!("two words"), json!(7), None),
        (json!(long), json!(null), None),
    ] {
        let more = merged(counts(TOOK), &json!({"model": model, "model_id": id}));
        let group = ended(&yard, &more).unwrap();
        assert_eq!(
            group.get("model").and_then(Value::as_str),
            expected,
            "{more}"
        );
        assert_eq!(group["tokens"]["input"], 74, "{more}");
    }
}

#[test]
fn a_stop_that_names_another_conversation_or_a_background_agent_counts_nothing() {
    let yard = prompted(WINDOW);
    let stop = merged(WINDOW.stop(&yard, "s2", "turn-one"), &counts(TOOK));
    let nothing = |yard: &Yard| assert_eq!(waiting(yard, WINDOW), []);
    reply(
        &yard,
        &merged(stop.clone(), &json!({"is_background_agent": true})),
    );
    nothing(&yard);
    let other = json!({"conversation_id": "S2", "session_id": "S2"});
    reply(&yard, &merged(stop.clone(), &other));
    nothing(&yard);
    reply(&yard, &stop);
    assert_eq!(waiting(&yard, WINDOW), one("turn-one"));
}
