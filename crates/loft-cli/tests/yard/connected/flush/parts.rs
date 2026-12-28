//! The parts of a batch that does not go, once its probe has gone: halves, and halves of halves,
//! the older first, until each goes or holds one entry; and the mark a version that does not go
//! alone, nor once more right after that, gets, which puts it off for an hour while the run goes on
//! without it.

use serde_json::{Value, json};
use software_plant::YardServer;
use software_plant::http::{Answer, Request, Responder, Server};

use super::outcomes::dead;
use super::scripted::{
    FORBIDDEN, blocking, coming_back, entries_put, problem, scripted, sent, settling, storing,
};
use crate::common::remote::signed_in::real_now;
use crate::common::yard::Yard;
use crate::yard::connected::mode::{
    come_back_after, connected, flush, flush_record, keys, readdress, seconds_of,
};

/// The places among `put` of the entries each request to `server` carried.
fn places(server: &YardServer, put: &[String]) -> Vec<Vec<usize>> {
    let place = |key: &String| put.iter().position(|each| each == key).unwrap();
    sent(&server.requests())
        .iter()
        .map(|batch| batch.iter().map(place).collect())
        .collect()
}

#[test]
fn after_the_probe_the_rest_goes_in_halves_older_first_and_no_part_has_a_probe_of_its_own() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 8, 0..1, (403, FORBIDDEN));
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        places(&server, &put),
        [
            vec![0, 1, 2, 3, 4, 5, 6, 7],
            vec![7],
            vec![0, 1, 2],
            vec![0],
            vec![0],
            vec![1, 2],
            vec![3, 4, 5, 6],
        ]
    );
}

#[test]
fn both_halves_of_a_part_that_does_not_go_are_sent_before_any_newer_part() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 9, 2..3, (403, FORBIDDEN));
    flush(&yard, &connected(&server.url()));
    assert_eq!(
        places(&server, &put)[2..],
        [
            vec![0, 1, 2, 3],
            vec![0, 1],
            vec![2, 3],
            vec![2],
            vec![2],
            vec![3],
            vec![4, 5, 6, 7],
        ]
    );
}

#[test]
fn an_entry_that_went_as_the_probe_is_not_sent_again() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 20, 0..1, (403, FORBIDDEN));
    flush(&yard, &connected(&server.url()));
    let sent = places(&server, &put);
    assert_eq!(sent[1], [19]);
    assert_eq!(sent.iter().flatten().filter(|at| **at == 19).count(), 1);
}

#[test]
fn an_entry_of_a_half_not_sent_yet_that_went_as_the_probe_is_not_sent_with_its_half() {
    let yard = Yard::new();
    let put = entries_put(&yard, 4);
    // The batch is too large, and its older half does not go.
    let answers = vec![problem(413, "too_large"), problem(403, "forbidden")];
    let server = scripted(&yard, answers);
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        sent(&server.requests()),
        [
            &put[..],
            &put[..2],
            &put[3..],
            &put[..1],
            &put[1..2],
            &put[2..3]
        ]
    );
}

#[test]
fn a_rest_of_one_entry_is_sent_alone_and_once_more_and_marked_where_it_does_not_go() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 2, 0..1, (403, FORBIDDEN));
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        places(&server, &put),
        [vec![0, 1], vec![1], vec![0], vec![0]]
    );
    assert_eq!(keys(&yard), put[..1]);
    assert_eq!(flushed["later"], 1);
}

#[test]
fn where_the_oldest_of_41_entries_does_not_go_one_run_sends_the_40_others() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 41, 0..1, (403, FORBIDDEN));
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        (&flushed["sent"], &flushed["later"], &flushed["remaining"]),
        (&json!(40), &json!(1), &json!(0))
    );
    assert_eq!(keys(&yard), put[..1]);
    assert_eq!(server.records().len(), 40);
    assert_eq!(server.requests().len(), 13);
}

#[test]
fn where_the_newest_of_41_entries_does_not_go_two_runs_send_the_40_others() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 41, 40..41, (403, FORBIDDEN));
    let variables = connected(&server.url());
    let (code, first) = flush(&yard, &variables);
    assert_eq!((code, &first["outcome"]), (Some(1), &json!("failed")));
    assert_eq!((&first["sent"], &first["later"]), (&json!(32), &json!(0)));
    come_back_after(&yard, &server.url(), real_now() - 1);
    let (code, second) = flush(&yard, &variables);
    assert_eq!((code, &second["outcome"]), (Some(0), &json!("sent")));
    assert_eq!((&second["sent"], &second["later"]), (&json!(8), &json!(1)));
    assert_eq!(keys(&yard), put[40..]);
    assert_eq!(server.records().len(), 40);
}

#[test]
fn twelve_entries_at_the_head_of_60_that_do_not_go_are_marked_in_one_run_that_sends_the_rest() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 60, 0..12, (403, FORBIDDEN));
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        (&flushed["sent"], &flushed["later"]),
        (&json!(48), &json!(12))
    );
    assert_eq!(keys(&yard), put[..12]);
}

#[test]
fn a_part_that_goes_is_settled_as_any_batch_is() {
    let yard = Yard::new();
    let put = entries_put(&yard, 5);
    // The probe is the newest; the older half of the rest gives each entry an end of its own.
    let answers = vec![
        problem(403, "forbidden"),
        settling(&[(&put[4], "stored")]),
        settling(&[
            (&put[0], "refused too_old"),
            (&put[1], "later unknown_record"),
        ]),
        problem(400, "invalid_request"),
    ];
    let server = scripted(&yard, answers);
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        dead(&yard),
        [
            (format!("{}.json", put[0]), "refused too_old".to_owned()),
            (format!("{}.json", put[2]), "400 invalid_request".to_owned()),
            (format!("{}.json", put[3]), "400 invalid_request".to_owned()),
        ]
    );
    assert_eq!(keys(&yard), put[1..2]);
    assert_eq!(
        flush_record(&yard, &server.url())["later"],
        json!({ &put[1]: "unknown_record" })
    );
}

#[test]
fn an_entry_that_does_not_go_alone_stays_in_the_outbox_marked_for_an_hour() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 5, 1..2, (403, FORBIDDEN));
    let before = real_now();
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    let after = real_now();
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(flushed["notBefore"], Value::Null);
    assert_eq!(flushed["errors"], json!([]));
    assert_eq!(keys(&yard), put[1..2]);
    assert_eq!(dead(&yard), Vec::new());
    let record = flush_record(&yard, &server.url());
    assert_eq!(record["later"], json!({ &put[1]: "403 forbidden" }));
    assert_eq!(record["failures"], 0);
    let until = seconds_of(&record["laterNotBefore"]);
    assert!((before + 3600..=after + 3600).contains(&until), "{until}");
    let requests = server.requests().len();
    let (_, again) = flush(&yard, &connected(&server.url()));
    assert_eq!(again["outcome"], "empty");
    assert_eq!(server.requests().len(), requests);
}

#[test]
fn the_mark_holds_the_status_and_its_code_or_the_status_alone() {
    for (status, body, mark) in [
        (403, FORBIDDEN, "403 forbidden"),
        (401, FORBIDDEN, "401 forbidden"),
        (401, r#"{"title":"Unauthorized"}"#, "401"),
        (413, "Request Entity Too Large", "413"),
        (502, "<html>Bad Gateway</html>", "502"),
        (200, "not json", "200"),
    ] {
        let yard = Yard::new();
        let (server, put) = blocking(&yard, 3, 0..1, (status, body));
        let (_, flushed) = flush(&yard, &connected(&server.url()));
        assert_eq!(flushed["outcome"], "sent", "{mark}");
        assert_eq!(
            flush_record(&yard, &server.url())["later"],
            json!({ &put[0]: mark })
        );
    }
}

#[test]
fn the_mark_of_a_version_that_draws_no_answer_in_time_is_no_answer() {
    let yard = Yard::new();
    let put = entries_put(&yard, 2);
    let server = YardServer::blocking(&put[..1], None);
    readdress(&yard, &server.url());
    let mut variables = connected(&server.url()).to_vec();
    variables.push(("LOFT_YARD_SERVER_TIMEOUT", "1".to_owned()));
    let (code, flushed) = flush(&yard, &variables);
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        flush_record(&yard, &server.url())["later"],
        json!({ &put[0]: "no-answer" })
    );
}

#[test]
fn after_an_entry_is_marked_the_next_batch_is_sent_in_the_same_run() {
    let yard = Yard::new();
    let (server, put) = blocking(&yard, 20, 15..16, (403, FORBIDDEN));
    flush(&yard, &connected(&server.url()));
    let sent = places(&server, &put);
    let marked = sent.iter().rposition(|batch| *batch == [15]).unwrap();
    assert_eq!(sent[marked + 1..], [vec![16, 17, 18]]);
}

/// The outcome of a run over 3 entries of which the oldest does not go alone, and is answered
/// `again` when it is sent once more: the yard, the oldest entry's key and the run's outcome.
fn once_more(again: impl FnOnce(&str) -> Answer) -> (Yard, String, Value) {
    let yard = Yard::new();
    let put = entries_put(&yard, 3);
    let answers = vec![
        problem(502, "bad_gateway"),
        settling(&[(&put[2], "stored")]),
        problem(502, "bad_gateway"),
        again(&put[0]),
    ];
    let server = scripted(&yard, answers);
    let (_, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!(sent(&server.requests())[2..4], [&put[..1], &put[..1]]);
    let record = flush_record(&yard, &server.url());
    let mark = &record["later"][&put[0]];
    assert!(!mark.to_string().contains("502"), "{record}");
    (yard, put[0].clone(), flushed["outcome"].clone())
}

#[test]
fn an_entry_that_goes_when_it_is_sent_once_more_is_settled_by_that_answer_and_not_marked() {
    for (outcome, buried) in [
        ("stored", None),
        ("held", None),
        ("refused too_old", Some("refused too_old")),
    ] {
        let (yard, key, ended) = once_more(|key| settling(&[(key, outcome)]));
        assert_eq!(ended, "sent", "{outcome}");
        assert_eq!(keys(&yard), Vec::<String>::new(), "{outcome}");
        let moved: Vec<(String, String)> = buried
            .map(|why| (format!("{key}.json"), why.to_owned()))
            .into_iter()
            .collect();
        assert_eq!(dead(&yard), moved, "{outcome}");
    }
}

#[test]
fn a_run_asked_to_come_back_or_refused_its_token_when_it_sends_once_more_ends_so_unmarked() {
    for (answer, outcome) in [
        (coming_back(), "paused"),
        (problem(401, "unauthenticated"), "failed"),
    ] {
        let (yard, key, ended) = once_more(|_| answer);
        assert_eq!(ended, outcome);
        assert_eq!(keys(&yard)[0], key, "{outcome}");
        assert_eq!(keys(&yard).len(), 2, "{outcome}");
    }
}

/// A Yard Server behind something that answers every second request `502`.
struct EverySecond(usize);

impl Responder for EverySecond {
    fn answer(&mut self, request: &Request) -> Answer {
        self.0 += 1;
        if self.0.is_multiple_of(2) {
            problem(502, "bad_gateway")
        } else {
            storing(request)
        }
    }
}

#[test]
fn where_every_second_request_is_answered_502_every_entry_goes_and_none_is_marked() {
    let yard = Yard::new();
    entries_put(&yard, 41);
    let server = Server::start(EverySecond(0));
    readdress(&yard, &server.url());
    let (code, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        (&flushed["sent"], &flushed["later"]),
        (&json!(41), &json!(0))
    );
    assert_eq!(flush_record(&yard, &server.url())["later"], json!({}));
    // An entry was sent alone twice, so that the run met what the second time is for.
    let requests = sent(&server.requests());
    assert!(
        requests
            .windows(2)
            .any(|two| two[0] == two[1] && two[0].len() == 1)
    );
}
