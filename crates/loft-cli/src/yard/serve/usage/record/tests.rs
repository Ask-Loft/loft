use serde_json::{Value, json};

use super::{Kept, counted_toward, kept};

/// A run's events: its turn's start, two requests, `e1` and `e2`, and its turn's end.
fn events() -> Vec<Value> {
    vec![
        json!({"kind": "turn.start", "eventId": "t:turn.start"}),
        json!({"kind": "request", "eventId": "e1"}),
        json!({"kind": "request", "eventId": "e2"}),
        json!({"kind": "turn.end", "eventId": "t:turn.end"}),
    ]
}

fn answer(recorded: u64, skipped: u64, rejected: &Value, repeated: &Value) -> Value {
    json!({
        "recorded": recorded,
        "skipped": skipped,
        "rejected": rejected,
        "repeated": repeated,
        "unwritten": [],
    })
}

fn read(answer: &Value) -> Kept {
    kept(answer, &events()).expect("an answer that accounts for every event")
}

#[test]
fn an_answer_that_kept_every_event_counts_each_request() {
    let kept = read(&answer(4, 0, &json!([]), &json!([])));
    assert_eq!(
        (kept.counted, kept.errors.len(), kept.warnings.len()),
        (2, 0, 0)
    );
}

#[test]
fn a_request_recorded_before_is_kept_but_not_counted() {
    let kept = read(&answer(4, 0, &json!([]), &json!([0, 1, 3])));
    assert_eq!((kept.counted, kept.errors.len()), (1, 0));
}

#[test]
fn a_rejected_request_is_named_and_not_counted() {
    let rejected = json!([{"index": 2, "message": "eventId was already used"}]);
    let kept = read(&answer(3, 0, &rejected, &json!([])));
    assert_eq!(kept.counted, 1);
    assert!(
        kept.errors[0].to_string().contains("`e2` was not kept"),
        "{:?}",
        kept.errors
    );
}

#[test]
fn a_rejected_turn_is_a_warning_and_leaves_the_requests_counted() {
    let rejected = json!([{"index": 0, "message": "eventId was already used"}]);
    let kept = read(&answer(3, 0, &rejected, &json!([])));
    assert_eq!((kept.counted, kept.errors.len()), (2, 0));
    assert!(
        kept.warnings[0].contains("t:turn.start"),
        "{:?}",
        kept.warnings
    );
}

#[test]
fn a_skipped_batch_counts_nothing_and_names_each_request() {
    let kept = read(&answer(0, 4, &json!([]), &json!([])));
    assert_eq!(kept.counted, 0);
    let errors = format!("{:?}", kept.errors);
    assert!(
        errors.contains("`e1` was skipped") && errors.contains("`e2` was skipped"),
        "{errors}"
    );
}

#[test]
fn a_session_file_left_unwritten_is_a_warning_and_leaves_the_request_counted() {
    let mut given = answer(4, 0, &json!([]), &json!([]));
    given["unwritten"] = json!([{"index": 1, "message": "disk full"}]);
    let kept = read(&given);
    assert_eq!((kept.counted, kept.errors.len()), (2, 0));
    assert!(
        kept.warnings[0].contains("disk full"),
        "{:?}",
        kept.warnings
    );
}

#[test]
fn an_answer_that_does_not_name_the_events_held_before_asks_for_a_restart() {
    let older = json!({"recorded": 4, "skipped": 0, "rejected": []});
    let refusal = kept(&older, &events()).err().expect("a refusal");
    assert!(refusal.to_string().contains("restart"), "{refusal}");
}

#[test]
fn an_answer_that_does_not_account_for_every_event_is_refused() {
    for given in [
        answer(2, 0, &json!([]), &json!([])),
        answer(4, 0, &json!([]), &json!([9])),
        answer(4, 0, &json!([{"index": "x"}]), &json!([])),
        json!({"recorded": 4}),
        json!(null),
    ] {
        assert!(kept(&given, &events()).is_err(), "{given}");
    }
}

/// The result's stage and warning where the page server counted the requests toward `stages`,
/// by their keys, which name stages of the same id here, and the task was in `review` when read.
fn toward(stages: &[Option<&str>]) -> (Value, Option<String>) {
    let stages: Vec<Option<String>> = stages.iter().map(|s| s.map(ToOwned::to_owned)).collect();
    counted_toward("review", &stages, ToOwned::to_owned, "r1")
}

#[test]
fn requests_counted_toward_the_stage_read_name_it_with_no_warning() {
    assert_eq!(toward(&[Some("review")]), (json!("review"), None));
    assert_eq!(toward(&[]), (json!("review"), None));
}

#[test]
fn a_task_that_moved_before_the_page_server_counted_its_requests_names_the_stage_they_count_toward()
{
    let (stage, warning) = toward(&[Some("build")]);
    assert_eq!(stage, json!("build"));
    let warning = warning.expect("a warning");
    assert!(
        warning.contains("moved to stage `build`") && warning.contains("not toward `review`"),
        "{warning}"
    );
}

#[test]
fn requests_counted_toward_no_stage_name_none_and_say_so() {
    let (stage, warning) = toward(&[None]);
    assert_eq!(stage, Value::Null);
    let warning = warning.expect("a warning");
    assert!(warning.contains("toward no stage"), "{warning}");
}

#[test]
fn answers_that_name_the_stages_kept_read_each_requests_stage_once() {
    let mut answer = answer(4, 0, &json!([]), &json!([]));
    answer["stages"] = json!([
        {"index": 0, "stage": "turn"},
        {"index": 1, "stage": "build"},
        {"index": 2, "stage": "build"},
        {"index": 3, "stage": "turn"},
    ]);
    assert_eq!(read(&answer).stages, vec![Some("build".to_owned())]);
}
