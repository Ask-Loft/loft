//! One run over several Yard Servers, each covered by a sign-in to its own remote: each gets its
//! own entries under its own token, one that fails or is paused holds up no other, and one result
//! speaks for all.

use std::fs;

use serde_json::{Value, json};
use software_plant::remote::Remote;
use software_plant::yard_server::Behavior;

use super::{batches, bearers, before, covered, kept, token_requests, waiting};
use crate::common::remote::signed_in::{granted_over, keep, real_now};
use crate::common::stderr;
use crate::common::yard::Yard;
use crate::yard::connected::mode::{
    come_back_after, dated, entries, flush, flush_json, flush_record, outbox, seconds_of,
};

/// A machine signed in to `remotes`, with one entry waiting for the Yard Server of each.
fn one_for_each(remotes: &[&Remote]) -> Yard {
    let yard = Yard::new();
    covered(&yard, remotes, 3600);
    for remote in remotes {
        waiting(&yard, remote, 1);
    }
    yard
}

/// Writes a record of an earlier run for each Yard Server, that ended when `ended` says.
fn ended(yard: &Yard, runs: &[(&Remote, &str)]) {
    let records: serde_json::Map<String, Value> = runs
        .iter()
        .map(|(remote, ended)| {
            let record = json!({ "ended": ended, "outcome": "sent" });
            (remote.companion("yard"), record)
        })
        .collect();
    fs::write(flush_json(yard), Value::from(records).to_string()).unwrap();
}

#[test]
fn entries_for_two_yard_servers_go_in_one_run_each_to_its_own_address_under_its_own_token() {
    let remotes = [before(Behavior::Accepting), before(Behavior::Accepting)];
    let yard = one_for_each(&remotes.each_ref());
    let expected: Vec<Value> = entries(&yard)
        .iter()
        .map(|entry| entry["record"].clone())
        .collect();
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["outcome"]), (Some(0), &json!("sent")));
    assert_eq!((&sent["sent"], &sent["remaining"]), (&json!(2), &json!(0)));
    for (remote, record) in remotes.iter().zip(expected) {
        assert_eq!(remote.records("yard"), [record]);
        let token = &kept(&yard, remote)["resources"][0]["accessToken"];
        assert_eq!(json!(bearers(remote)), json!([token]));
    }
}

#[test]
fn with_one_yard_server_down_the_entries_for_another_go_and_the_error_names_the_one() {
    // The run sends to one with no run recorded first, so the one that is down goes first.
    let (down, up) = (before(Behavior::Failing(500)), before(Behavior::Accepting));
    let yard = one_for_each(&[&down, &up]);
    ended(&yard, &[(&up, "2026-01-01T00:00:00Z")]);
    let (code, failed) = flush(&yard, &[]);
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(
        (&failed["sent"], &failed["remaining"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(up.records("yard").len(), 1);
    let errors = failed["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1);
    let message = errors[0]["message"].as_str().unwrap();
    let address = down.companion("yard");
    assert!(message.starts_with(&format!("{address}: ")), "{message}");
    assert!(message.contains("500"), "{message}");
    let why = flush_record(&yard, &address)["why"].clone();
    assert!(!why.as_str().unwrap().contains(&address), "{why}");
}

#[test]
fn a_paused_address_gets_no_request_and_the_entries_for_another_go() {
    let (paused, up) = (before(Behavior::Accepting), before(Behavior::Accepting));
    let yard = one_for_each(&[&paused, &up]);
    // The paused address's token has expired: a run that asked for one would be seen.
    keep(
        &yard.scratch,
        &json!({
            paused.address(): granted_over(&paused, &["yard"], 0),
            up.address(): granted_over(&up, &["yard"], 3600),
        }),
    );
    // The run turns to the paused address first.
    ended(
        &yard,
        &[
            (&paused, "2026-01-01T00:00:00Z"),
            (&up, "2026-01-02T00:00:00Z"),
        ],
    );
    let until = real_now() + 600;
    come_back_after(&yard, &paused.companion("yard"), until);
    let (code, result) = flush(&yard, &[]);
    assert_eq!((code, &result["outcome"]), (Some(0), &json!("paused")));
    assert_eq!(
        (&result["sent"], &result["remaining"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(seconds_of(&result["notBefore"]), until);
    assert_eq!(paused.requests().len(), 0);
    assert_eq!(up.records("yard").len(), 1);
}

#[test]
fn with_two_addresses_paused_the_earlier_of_their_times_is_given() {
    let remotes = [before(Behavior::Accepting), before(Behavior::Accepting)];
    let yard = one_for_each(&remotes.each_ref());
    let past = "2026-01-01T00:00:00Z";
    ended(&yard, &[(&remotes[0], past), (&remotes[1], past)]);
    let now = real_now();
    for (remote, after) in remotes.iter().zip([1200, 600]) {
        come_back_after(&yard, &remote.companion("yard"), now + after);
    }
    let (_, paused) = flush(&yard, &[]);
    assert_eq!(paused["outcome"], "paused");
    assert_eq!(paused["notBefore"], dated(now + 600));
}

#[test]
fn the_address_whose_last_run_ended_the_longest_ago_goes_first_and_one_with_none_before_it() {
    let mut remotes = [(); 3].map(|()| before(Behavior::Accepting));
    // The order expected is neither that of the addresses nor its reverse.
    remotes.sort_by_key(Remote::address);
    let [latest, none, earliest] = &remotes;
    let yard = one_for_each(&remotes.each_ref());
    ended(
        &yard,
        &[
            (latest, "2026-01-03T00:00:00Z"),
            (earliest, "2026-01-02T00:00:00Z"),
        ],
    );
    let output = yard
        .scratch
        .command(Some(&yard.git), &yard.clock)
        .args(["yard", "flush"])
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let order = [none, earliest, latest].map(|remote| remote.companion("yard"));
    assert!(
        line.starts_with(&format!(
            "sent to Yard Server at {}: 3 sent",
            order.join(", ")
        )),
        "{line}{}",
        stderr(&output)
    );
}

#[test]
fn an_entry_of_a_newer_format_is_counted_once_over_two_addresses() {
    let remotes = [before(Behavior::Accepting), before(Behavior::Accepting)];
    let yard = one_for_each(&remotes.each_ref());
    let newer = json!({"format": "yardlog-outbox/9", "to": {"endpoint": "https://y.example"}});
    let file = outbox(&yard).join("00000000-0000-7000-8000-000000000002.json");
    fs::write(file, newer.to_string()).unwrap();
    let (_, sent) = flush(&yard, &[]);
    assert_eq!((&sent["sent"], &sent["skipped"]), (&json!(2), &json!(1)));
}

#[test]
fn an_address_the_network_client_refuses_gets_no_request_and_the_entries_for_another_go() {
    let up = before(Behavior::Accepting);
    let yard = one_for_each(&[&up]);
    let origin = "http://192.0.2.1:9";
    let mut refused = granted_over(&up, &["yard"], 0);
    refused["resource"] = json!(format!("{origin}/documents"));
    refused["resources"][0]["resource"] = json!(format!("{origin}/yard"));
    let remote = format!("{origin}/documents/one/remote");
    keep(
        &yard.scratch,
        &json!({ up.address(): kept(&yard, &up), remote: refused }),
    );
    let (code, failed) = flush(&yard, &[]);
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    let message = failed["errors"][0]["message"].as_str().unwrap();
    let says = format!("the address {origin}/yard is refused");
    assert!(message.contains(&says), "{message}");
    assert_eq!((batches(&up), token_requests(&up)), (1, 0));
}
