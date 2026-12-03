use serde_json::{Value, json};

use super::kept;

/// A run's events: its turn's start, two requests, `e1` and `e2`, and its turn's end.
fn events() -> Vec<Value> {
    vec![
        json!({"kind": "turn.start", "eventId": "t:turn.start"}),
        json!({"kind": "request", "eventId": "e1"}),
        json!({"kind": "request", "eventId": "e2"}),
        json!({"kind": "turn.end", "eventId": "t:turn.end"}),
    ]
}

#[test]
fn an_answer_that_kept_every_event_counts_each_request() {
    let answer = json!({"recorded": 4, "skipped": 0, "rejected": [], "repeated": []});
    assert_eq!(kept(&answer, &events()), (2, Vec::new()));
}

#[test]
fn a_request_recorded_before_is_kept_but_not_counted() {
    let answer = json!({"recorded": 4, "skipped": 0, "rejected": [], "repeated": [0, 1, 3]});
    assert_eq!(kept(&answer, &events()), (1, Vec::new()));
}

#[test]
fn a_rejected_request_is_named_and_not_counted() {
    let rejected = json!([{"index": 2, "message": "eventId was already used"}]);
    let answer = json!({"recorded": 3, "skipped": 0, "rejected": rejected, "repeated": []});
    let (counted, errors) = kept(&answer, &events());
    assert_eq!(counted, 1);
    assert!(
        errors[0].to_string().contains("`e2` was not kept"),
        "{errors:?}"
    );
}

#[test]
fn a_skipped_batch_counts_nothing_and_says_so() {
    let answer = json!({"recorded": 0, "skipped": 4, "rejected": [], "repeated": []});
    let (counted, errors) = kept(&answer, &events());
    assert_eq!(counted, 0);
    assert!(
        errors[0].to_string().contains("no open Yard Log"),
        "{errors:?}"
    );
}

#[test]
fn an_answer_that_does_not_account_for_every_event_is_an_error() {
    for answer in [
        json!({"recorded": 0}),
        json!({"recorded": 2, "skipped": 0, "rejected": []}),
        json!({"skipped": 0, "rejected": []}),
        json!(null),
    ] {
        let (counted, errors) = kept(&answer, &events());
        assert_eq!(counted, 0, "{answer}");
        assert!(
            errors
                .iter()
                .any(|e| e.to_string().contains("does not account")),
            "{answer}"
        );
    }
}
