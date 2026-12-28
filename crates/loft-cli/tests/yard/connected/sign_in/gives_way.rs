//! A kept sign-in whose access token Yard Server refuses gives way to the next that covers it: the
//! run sends the same request again with that one's token, and asks no sign-in twice. Where none is
//! left the run fails, and the address waits for a new sign-in only where each was refused.

use serde_json::{Value, json};
use software_plant::http::Request;
use software_plant::remote::{Remote, document_address};
use software_plant::yard_server::Behavior;

use super::refused::{lapsed, refused};
use super::unsigned::{failure, names_the_login, withdrawn};
use super::{batches, bearers, before, token_requests, waiting};
use crate::common::remote::signed_in::{granted_over, keep};
use crate::common::yard::Yard;
use crate::yard::connected::flush::scripted::{entries_put, problem, scripted, sent, settling};
use crate::yard::connected::mode::{flush, flush_record, keys};

/// The access token that `sign_in` keeps for its Yard Server.
fn token(sign_in: &Value) -> &str {
    sign_in["resources"][0]["accessToken"].as_str().unwrap()
}

/// A sign-in over the Yard Server of `remote` whose token has not expired.
fn live(remote: &Remote) -> Value {
    granted_over(remote, &["yard"], 3600)
}

/// A machine that keeps `sign_ins`, each to a document of `remote` of its own, in the order of the
/// documents' addresses, with `count` entries for its Yard Server: the machine and the addresses.
fn keeping(remote: &Remote, sign_ins: &[&Value], count: usize) -> (Yard, Vec<String>) {
    let yard = Yard::new();
    let addresses: Vec<String> = ["a", "b", "c"][..sign_ins.len()]
        .iter()
        .map(|key| document_address(remote.origin(), key))
        .collect();
    let kept: serde_json::Map<String, Value> = addresses
        .iter()
        .cloned()
        .zip(sign_ins.iter().map(|one| (*one).clone()))
        .collect();
    keep(&yard.scratch, &Value::from(kept));
    waiting(&yard, remote, count);
    (yard, addresses)
}

#[test]
fn of_two_sign_ins_of_which_yard_server_refuses_the_first_the_second_sends_every_entry_in_one_run()
{
    let remote = before(Behavior::Accepting);
    let (first, second) = (withdrawn(live(&remote)), live(&remote));
    let (yard, _) = keeping(&remote, &[&first, &second], 20);
    let (code, flushed) = flush(&yard, &[]);
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(
        (&flushed["sent"], &flushed["errors"]),
        (&json!(20), &json!([]))
    );
    assert_eq!(keys(&yard), Vec::<String>::new());
    // The first is not asked again for the second batch.
    let second = token(&second);
    assert_eq!(bearers(&remote), [token(&first), second, second]);
    let record = flush_record(&yard, &remote.companion("yard"));
    assert_eq!(
        (&record["failures"], &record["refusedClients"]),
        (&json!(0), &json!([]))
    );
}

#[test]
fn a_sign_in_that_gives_no_token_is_passed_over_for_the_one_after_it() {
    let remote = before(Behavior::Accepting);
    let last = live(&remote);
    let sign_ins = [&withdrawn(live(&remote)), &lapsed(&remote), &last];
    let (yard, _) = keeping(&remote, &sign_ins, 1);
    assert_eq!(flush(&yard, &[]).1["outcome"], "sent");
    assert_eq!(bearers(&remote), ["one-yard-server-refuses", token(&last)]);
    assert_eq!(token_requests(&remote), 1);
}

/// The bearer token `request` carried.
fn bearer(request: &Request) -> &str {
    request.bearer().unwrap()
}

#[test]
fn the_request_that_was_refused_is_sent_again_whether_a_batch_a_probe_a_part_or_one_sent_once_more()
{
    for answered in 0..5 {
        let yard = Yard::new();
        let put = entries_put(&yard, 5);
        // The batch does not go, the probe does, and neither do the older half and its oldest.
        let mut answers = vec![
            problem(500, "internal_error"),
            settling(&[(&put[4], "stored")]),
            problem(500, "internal_error"),
            problem(500, "internal_error"),
        ];
        answers.truncate(answered);
        answers.push(problem(401, "unauthenticated"));
        let server = scripted(&yard, answers);
        let remote = before(Behavior::Accepting);
        let [first, second] = [(); 2].map(|()| {
            let mut sign_in = live(&remote);
            sign_in["resource"] = json!(format!("{}/documents", server.url()));
            sign_in["resources"][0]["resource"] = json!(server.url());
            sign_in
        });
        let [a, b] = ["a", "b"].map(|key| document_address(&server.url(), key));
        keep(&yard.scratch, &json!({ a: first, b: second }));
        let (code, flushed) = flush(&yard, &[]);
        assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("sent")));
        assert_eq!(keys(&yard), Vec::<String>::new(), "{answered}");
        let requests = server.requests();
        let carried = sent(&requests);
        assert_eq!(carried[answered], carried[answered + 1], "{answered}");
        let (refused, after) = requests.split_at(answered + 1);
        assert!(refused.iter().all(|one| bearer(one) == token(&first)));
        assert!(after.iter().all(|one| bearer(one) == token(&second)));
    }
}

#[test]
fn where_yard_server_refuses_every_sign_in_each_is_asked_once_named_and_recorded_as_refused() {
    let remote = before(Behavior::Accepting);
    let both = [withdrawn(live(&remote)), withdrawn(live(&remote))];
    let (yard, addresses) = keeping(&remote, &both.each_ref(), 2);
    let message = failure(&yard, &[], "sign-in");
    for address in &addresses {
        names_the_login(&message, address);
    }
    assert_eq!((batches(&remote), keys(&yard).len()), (2, 2));
    let clients = both.map(|sign_in| sign_in["clientId"].clone());
    assert_eq!(refused(&yard, &remote), json!(clients));
}

#[test]
fn a_sign_in_the_remote_refuses_and_one_yard_server_does_are_both_named_and_recorded() {
    let remote = before(Behavior::Accepting);
    let (one, other) = (lapsed(&remote), withdrawn(live(&remote)));
    for sign_ins in [[&one, &other], [&other, &one]] {
        let (yard, addresses) = keeping(&remote, &sign_ins, 1);
        let message = failure(&yard, &[], "sign-in");
        for address in &addresses {
            names_the_login(&message, address);
        }
        assert!(message.contains("has lapsed"), "{message}");
        let clients = sign_ins.map(|sign_in| sign_in["clientId"].clone());
        assert_eq!(refused(&yard, &remote), json!(clients));
    }
}

#[test]
fn where_yard_server_refuses_one_sign_in_and_another_got_no_answer_no_wait_is_recorded() {
    let remote = before(Behavior::Accepting);
    let mut unanswered = granted_over(&remote, &["yard"], 0);
    // Nothing listens there.
    unanswered["tokenEndpoint"] = json!("http://127.0.0.1:1");
    let other = withdrawn(live(&remote));
    for sign_ins in [[&unanswered, &other], [&other, &unanswered]] {
        let (yard, _) = keeping(&remote, &sign_ins, 1);
        let message = failure(&yard, &[], "sign-in");
        for named in ["401", "did not answer"] {
            assert!(message.contains(named), "{named}: {message}");
        }
        assert_eq!(refused(&yard, &remote), json!([]));
    }
}
