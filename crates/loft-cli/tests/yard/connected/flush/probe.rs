//! The probe: after a batch that does not go, a flush sends one other entry alone, which tells one
//! version that does not go from a Yard Server that takes nothing. Which entry it is, how it is
//! settled, and how a run ends whose probe does not go, or that has no entry to probe with.

use std::fs;

use serde_json::{Value, json};
use software_plant::YardServer;

use super::outcomes::{dead, waiting};
use super::scripted::{
    FORBIDDEN, blocking, coming_back, entries_put, problem, scripted, sent, settling,
};
use crate::common::remote::signed_in::real_now;
use crate::common::yard::Yard;
use crate::yard::connected::mode::{
    come_back_after, connected, flush, flush_json, flush_record, keys, notes, outbox, readdress,
    write,
};

/// Makes the file of the entry `key` so large that no other entry fits its batch.
fn alone(yard: &Yard, key: &str) {
    let file = outbox(yard).join(format!("{key}.json"));
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}{}", " ".repeat(1 << 20))).unwrap();
}

#[test]
fn after_a_batch_has_gone_the_probe_is_the_newest_entry_in_the_batch_or_not() {
    for count in [3, 20] {
        let yard = Yard::new();
        let (server, put) = blocking(&yard, count, 0..1, (403, FORBIDDEN));
        flush(&yard, &connected(&server.url()));
        assert_eq!(sent(&server.requests())[1], [put[count - 1].clone()]);
    }
}

#[test]
fn after_failed_runs_in_a_row_the_probe_is_as_many_places_before_the_newest_and_starts_again() {
    let yard = Yard::new();
    let server = YardServer::failing(500);
    let put = waiting(&yard, &server.url(), 3);
    for run in 0..5 {
        flush(&yard, &connected(&server.url()));
        assert_eq!(flush_record(&yard, &server.url())["failures"], run + 1);
        come_back_after(&yard, &server.url(), real_now() - 1);
    }
    let probes: Vec<Vec<String>> = sent(&server.requests())
        .into_iter()
        .skip(1)
        .step_by(2)
        .collect();
    let expected = [2, 1, 0, 2, 1].map(|at: usize| vec![put[at].clone()]);
    assert_eq!(probes, expected);
}

#[test]
fn once_a_batch_of_the_run_has_gone_the_probe_is_the_newest_again_whatever_runs_failed_before() {
    let yard = Yard::new();
    let put = entries_put(&yard, 20);
    let down = YardServer::failing(500);
    readdress(&yard, &down.url());
    flush(&yard, &connected(&down.url()));
    let failed = flush_record(&yard, &down.url());
    let server = YardServer::blocking(&put[16..17], Some((403, FORBIDDEN)));
    readdress(&yard, &server.url());
    let mut record = json!({});
    record[server.url()] = failed;
    fs::write(flush_json(&yard), record.to_string()).unwrap();
    come_back_after(&yard, &server.url(), real_now() - 1);
    flush(&yard, &connected(&server.url()));
    assert_eq!(sent(&server.requests())[2], [put[19].clone()]);
}

#[test]
fn a_batch_of_one_that_does_not_go_is_probed_by_another_entry_and_sent_again_as_a_part_is() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 3, 0..1, (403, FORBIDDEN));
    alone(&yard, &put[0]);
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        sent(&server.requests()),
        [0, 2, 0, 0, 1].map(|at: usize| vec![put[at].clone()])
    );
    assert_eq!(
        flush_record(&yard, &server.url())["later"],
        json!({ &put[0]: "403 forbidden" })
    );
}

#[test]
fn a_probe_never_is_the_batch_s_one_entry_even_where_the_count_of_places_falls_on_it() {
    let yard = Yard::new();
    let put = entries_put(&yard, 2);
    let server = YardServer::failing(500);
    readdress(&yard, &server.url());
    alone(&yard, &put[0]);
    for _ in 0..3 {
        flush(&yard, &connected(&server.url()));
        come_back_after(&yard, &server.url(), real_now() - 1);
    }
    let one_run = [&put[0], &put[1]].map(|key| vec![key.clone()]);
    assert_eq!(
        sent(&server.requests()),
        [one_run.clone(), one_run.clone(), one_run].concat()
    );
}

#[test]
fn a_batch_of_one_is_not_marked_later_where_the_answer_to_its_probe_ends_the_run() {
    for (answer, outcome) in [
        (problem(401, "unauthenticated"), "failed"),
        (coming_back(), "paused"),
        (problem(500, "internal_error"), "failed"),
    ] {
        let yard = Yard::new();
        let put = entries_put(&yard, 3);
        let server = scripted(&yard, vec![problem(500, "internal_error"), answer]);
        alone(&yard, &put[0]);
        let (_, flushed) = flush(&yard, &connected(&server.url()));
        let one_run = [&put[0], &put[2]].map(|key| vec![key.clone()]);
        assert_eq!(sent(&server.requests()), one_run);
        assert_eq!(keys(&yard), put);
        assert_eq!(flush_record(&yard, &server.url())["later"], json!({}));
        assert_eq!(flushed["outcome"], outcome);
    }
}

#[test]
fn a_probe_is_settled_by_its_answer_as_any_batch_of_one_is() {
    // Each answer to the probe, with the reason it lies in `dead/` for or the code it waits with.
    for (answer, buried, later) in [
        ("stored", None, None),
        ("held", None, None),
        ("conflict", Some("conflict"), None),
        ("refused too_old", Some("refused too_old"), None),
        ("later unknown_record", None, Some("unknown_record")),
    ] {
        let yard = Yard::new();
        let put = entries_put(&yard, 3);
        let probe = &put[2];
        let answers = vec![problem(403, "forbidden"), settling(&[(probe, answer)])];
        let server = scripted(&yard, answers);
        let (code, flushed) = flush(&yard, &connected(&server.url()));
        assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
        let moved: Vec<(String, String)> = buried
            .map(|why| (format!("{probe}.json"), why.to_owned()))
            .into_iter()
            .collect();
        assert_eq!(dead(&yard), moved, "{answer}");
        let waits: Vec<String> = later.map(|_| probe.clone()).into_iter().collect();
        assert_eq!(keys(&yard), waits, "{answer}");
        let recorded = flush_record(&yard, &server.url())["later"].clone();
        assert_eq!(recorded.get(probe).and_then(Value::as_str), later);
        let gone = usize::from(buried.is_none() && later.is_none());
        assert_eq!(flushed["sent"], 2 + gone, "{answer}");
    }
}

#[test]
fn a_probe_goes_where_yard_server_refuses_it_for_good_with_its_own_code() {
    for (status, code) in [(400, "invalid_request"), (413, "payload_too_large")] {
        let yard = Yard::new();
        let put = entries_put(&yard, 3);
        let answers = vec![problem(403, "forbidden"), problem(status, code)];
        let server = scripted(&yard, answers);
        let (_, flushed) = flush(&yard, &connected(&server.url()));
        assert_eq!(
            (&flushed["outcome"], &flushed["sent"]),
            (&json!("sent"), &json!(2))
        );
        assert_eq!(
            dead(&yard),
            [(format!("{}.json", put[2]), format!("{status} {code}"))]
        );
    }
}

#[test]
fn a_probe_with_a_400_or_413_without_yard_server_s_own_code_does_not_go() {
    for status in [400, 413] {
        let yard = Yard::new();
        let put = entries_put(&yard, 3);
        let answers = vec![problem(403, "forbidden"), problem(status, "too_much")];
        let server = scripted(&yard, answers);
        let (code, flushed) = flush(&yard, &connected(&server.url()));
        assert_eq!((code, &flushed["outcome"]), (Some(1), &json!("failed")));
        assert_eq!(server.requests().len(), 2);
        assert_eq!(keys(&yard), put);
    }
}

#[test]
fn a_refused_token_draws_one_request_a_run_and_marks_nothing_later() {
    let yard = Yard::new();
    let server = YardServer::accepting();
    let put = waiting(&yard, &server.url(), 20);
    let mut variables = connected(&server.url());
    variables[1].1 = "not-the-token".to_owned();
    let (code, flushed) = flush(&yard, &variables);
    assert_eq!((code, &flushed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        (&flushed["remaining"], &flushed["later"]),
        (&json!(20), &json!(0))
    );
    assert_eq!(flush_record(&yard, &server.url())["later"], json!({}));
    assert_eq!(keys(&yard), put);
}

#[test]
fn where_no_server_listens_no_run_in_a_row_marks_anything_later() {
    let yard = Yard::new();
    let endpoint = YardServer::refusing();
    let put = waiting(&yard, &endpoint, 20);
    for run in 1..=3 {
        let (code, flushed) = flush(&yard, &connected(&endpoint));
        assert_eq!((code, &flushed["outcome"]), (Some(1), &json!("failed")));
        let record = flush_record(&yard, &endpoint);
        assert_eq!(
            (
                &record["failures"],
                &record["later"],
                &record["laterNotBefore"]
            ),
            (&json!(run), &json!({}), &Value::Null)
        );
        come_back_after(&yard, &endpoint, real_now() - 1);
    }
    assert_eq!(keys(&yard), put);
    assert_eq!(dead(&yard), Vec::new());
}

#[test]
fn the_only_entry_for_the_address_that_does_not_go_fails_the_run_after_one_request_unmarked() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 1, 0..1, (403, FORBIDDEN));
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(server.requests().len(), 1);
    assert_eq!(flush_record(&yard, &server.url())["later"], json!({}));
    assert_eq!(keys(&yard), put);
}

#[test]
fn an_entry_put_off_within_the_hour_is_never_a_probe() {
    let yard = Yard::new();
    let put = entries_put(&yard, 2);
    let answers = vec![
        settling(&[(&put[0], "later unknown_record"), (&put[1], "held")]),
        problem(403, "forbidden"),
    ];
    let server = scripted(&yard, answers);
    let variables = connected(&server.url());
    flush(&yard, &variables);
    write(&yard, &notes(1), &variables);
    let (code, flushed) = flush(&yard, &variables);
    assert_eq!((code, &flushed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn a_run_whose_probe_does_not_go_says_why_the_batch_did_not() {
    let yard = Yard::new();
    let put = entries_put(&yard, 3);
    let answers = vec![problem(403, "forbidden"), problem(500, "internal_error")];
    let server = scripted(&yard, answers);
    let (_, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!(flushed["outcome"], "failed");
    let errors = flushed["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1);
    let message = errors[0]["message"].as_str().unwrap();
    assert!(message.contains("403 `forbidden`"), "{message}");
    assert_eq!(
        flush_record(&yard, &server.url())["why"],
        errors[0]["message"]
    );
    assert_eq!(keys(&yard), put);
}

#[test]
fn a_retry_after_to_a_probe_or_to_a_part_ends_the_run_paused_without_an_error() {
    let yard = Yard::new();
    let put = entries_put(&yard, 4);
    let server = scripted(&yard, vec![problem(403, "forbidden"), coming_back()]);
    let (code, paused) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &paused["outcome"]), (Some(0), &json!("paused")));
    assert_eq!(paused["errors"], json!([]));
    assert_eq!(server.requests().len(), 2);
    assert_eq!(keys(&yard), put);
    let answers = vec![
        problem(403, "forbidden"),
        settling(&[(&put[3], "stored")]),
        coming_back(),
    ];
    let server = scripted(&yard, answers);
    let (code, paused) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &paused["outcome"]), (Some(0), &json!("paused")));
    assert_eq!(paused["errors"], json!([]));
    assert_eq!(server.requests().len(), 3);
    assert_eq!(keys(&yard), put[..3]);
    assert_eq!(flush_record(&yard, &server.url())["later"], json!({}));
}
