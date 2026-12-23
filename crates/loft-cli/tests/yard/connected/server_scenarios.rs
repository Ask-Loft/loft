//! The scenarios a test scripts the Yard Server simulator with, beyond Yard Server's contract:
//! asking to come back later, refusing or putting off named versions, answering with a status
//! and a body the test names, letting no batch through that holds a named version, and refusing
//! bodies over a size it names. A real Yard Server cannot be scripted, so these run against the
//! simulator alone; the contract suite holds what both must answer alike.

use std::time::Duration;

use serde_json::{Value, json};
use software_plant::YardServer;
use software_plant::yard_server::{FORMAT, TOKEN};
use yardlog::Key;

use crate::common::remote::calls::agent;
use crate::common::yard::records::{fresh, git, one, record, session};
use crate::yard::connected::server_contract::{Target, outcomes};

/// The keys of the versions of `batch`, in its order.
fn keys(batch: &Value) -> Vec<String> {
    batch["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["version"]["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_simulator_that_asks_to_come_back_answers_its_status_and_retry_after() {
    for (status, code, retry_after) in [
        (429, "rate_limited", "120"),
        (503, "service_unavailable", "Wed, 21 Oct 2026 07:28:00 GMT"),
    ] {
        let server = YardServer::coming_back(status, retry_after);
        let answer = Target::simulated(&server).post(&fresh(1));
        assert_eq!(answer.status, status);
        assert_eq!(answer.body["code"], code);
        assert_eq!(answer.header("retry-after"), Some(retry_after));
        assert_eq!(server.records(), Vec::<Value>::new());
    }
}

#[test]
fn a_simulator_refusing_named_versions_refuses_them_and_stores_the_others() {
    let batch = fresh(3);
    let keys = keys(&batch);
    let server = YardServer::refusing_versions(&[(&keys[1], "too_old")]);
    let answer = Target::simulated(&server).post(&batch);
    assert_eq!(answer.status, 200);
    assert_eq!(outcomes(&answer), ["stored", "refused too_old", "stored"]);
    let held: Vec<Value> = server
        .records()
        .iter()
        .map(|record| record["version"]["key"].clone())
        .collect();
    assert_eq!(held, [json!(keys[0]), json!(keys[2])]);
}

#[test]
fn a_simulator_putting_named_versions_off_answers_them_later_and_stores_none_of_them() {
    let batch = fresh(2);
    let keys = keys(&batch);
    let server = YardServer::putting_off(&[(&keys[0], "unknown_report_version")]);
    let target = Target::simulated(&server);
    let answer = target.post(&batch);
    assert_eq!(
        outcomes(&answer),
        ["later unknown_report_version", "stored"]
    );
    assert_eq!(server.records(), vec![batch["records"][1].clone()]);
    let again = target.post(&batch);
    assert_eq!(outcomes(&again), ["later unknown_report_version", "held"]);
}

#[test]
fn a_simulator_answering_with_a_named_body_answers_exactly_it() {
    for body in [
        "not json at all",
        r#"{"format":"yardlog-answer/1","outcomes":[]}"#,
    ] {
        let server = YardServer::answering(body);
        let answer = agent()
            .post(Target::simulated(&server).batches())
            .header("Authorization", format!("Bearer {TOKEN}"))
            .header("Content-Type", "application/json")
            .send(fresh(1).to_string())
            .expect("the simulator answers");
        assert_eq!(answer.status(), 200);
        assert_eq!(answer.into_body().read_to_string().unwrap(), body);
        assert_eq!(server.records(), Vec::<Value>::new());
    }
}

#[test]
fn a_simulator_answering_with_a_named_status_and_body_answers_as_a_proxy_would() {
    let html = "<html><body>400 Bad Request</body></html>";
    let server = YardServer::answering_with(400, html);
    let answer = agent()
        .post(Target::simulated(&server).batches())
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Content-Type", "application/json")
        .send(fresh(1).to_string())
        .expect("the simulator answers");
    assert_eq!(answer.status(), 400);
    assert_eq!(answer.into_body().read_to_string().unwrap(), html);
    assert_eq!(server.records(), Vec::<Value>::new());
}

#[test]
fn a_simulator_blocking_a_named_version_stores_nothing_of_its_batch_and_takes_the_others() {
    let batch = fresh(3);
    let blocked = [keys(&batch)[1].clone()];
    let body = r#"{"title":"Forbidden","code":"forbidden"}"#;
    let server = YardServer::blocking(&blocked, Some((403, body)));
    let target = Target::simulated(&server);
    let answer = target.post(&batch);
    assert_eq!(answer.status, 403);
    assert_eq!(answer.body, serde_json::from_str::<Value>(body).unwrap());
    assert_eq!(server.records(), Vec::<Value>::new());
    let other = fresh(2);
    assert_eq!(outcomes(&target.post(&other)), ["stored", "stored"]);
    assert_eq!(
        server.records(),
        other["records"].as_array().unwrap().clone()
    );
}

#[test]
fn a_simulator_blocking_a_named_version_with_silence_never_answers_its_batch() {
    let batch = fresh(1);
    let server = YardServer::blocking(&keys(&batch), None);
    let silence = agent()
        .post(Target::simulated(&server).batches())
        .config()
        .timeout_global(Some(Duration::from_millis(300)))
        .build()
        .header("Authorization", format!("Bearer {TOKEN}"))
        .header("Content-Type", "application/json")
        .send(batch.to_string());
    assert!(silence.is_err());
    assert_eq!(server.records(), Vec::<Value>::new());
    let answer = Target::simulated(&server).post(&fresh(1));
    assert_eq!(outcomes(&answer), ["stored"]);
}

#[test]
fn a_simulator_refusing_bodies_over_a_size_refuses_them_with_413_and_stores_smaller_ones() {
    let small = fresh(1);
    let limit = small.to_string().len();
    let server = YardServer::limiting(limit);
    let target = Target::simulated(&server);
    let refused = target.post(&fresh(2));
    assert_eq!(refused.status, 413);
    assert_eq!(refused.body["code"], "payload_too_large");
    assert_eq!(server.records(), Vec::<Value>::new());
    let taken = target.post(&small);
    assert_eq!(outcomes(&taken), ["stored"]);
    assert_eq!(
        server.records(),
        small["records"].as_array().unwrap().clone()
    );
}

#[test]
fn a_version_sent_under_another_yard_log_leaves_one_record_under_the_first() {
    let server = YardServer::accepting();
    let target = Target::simulated(&server);
    let version = Key::mint().to_string();
    let first = record(&Key::mint().to_string(), &version, "a");
    target.post(&one(&first));
    target.post(&one(&record(&Key::mint().to_string(), &version, "a")));
    assert_eq!(server.records(), vec![first]);
}

#[test]
fn a_version_sent_again_with_other_contents_leaves_the_first_record_as_it_was() {
    let server = YardServer::accepting();
    let target = Target::simulated(&server);
    let (yard_log, version) = (Key::mint().to_string(), Key::mint().to_string());
    let first = record(&yard_log, &version, "first");
    target.post(&one(&first));
    let answer = target.post(&one(&record(&yard_log, &version, "second")));
    assert_eq!(outcomes(&answer), ["conflict"]);
    assert_eq!(server.records(), vec![first]);
}

#[test]
fn a_record_that_does_not_read_is_refused_and_the_others_are_stored() {
    let server = YardServer::accepting();
    let batch = fresh(2);
    let mut records = batch["records"].as_array().unwrap().clone();
    records.insert(
        1,
        json!({ "record": "version", "version": { "key": Key::mint().to_string() } }),
    );
    let answer = Target::simulated(&server).post(&json!({ "format": FORMAT, "records": records }));
    assert_eq!(
        outcomes(&answer),
        ["stored", "refused invalid_record", "stored"]
    );
    assert_eq!(
        server.records(),
        batch["records"].as_array().unwrap().clone()
    );
}

#[test]
fn a_record_of_a_kind_the_simulator_does_not_know_is_put_off_and_not_stored() {
    let server = YardServer::accepting();
    let batch = fresh(1);
    let mut records = batch["records"].as_array().unwrap().clone();
    records.push(json!({
        "record": "answer",
        "yardLog": Key::mint().to_string(),
        "version": { "key": Key::mint().to_string() },
    }));
    let answer = Target::simulated(&server).post(&json!({ "format": FORMAT, "records": records }));
    assert_eq!(outcomes(&answer), ["stored", "later unknown_record"]);
    assert_eq!(
        server.records(),
        batch["records"].as_array().unwrap().clone()
    );
}

#[test]
fn a_version_of_a_session_file_the_simulator_does_not_know_is_put_off_and_not_stored() {
    let server = YardServer::accepting();
    let whole = session("activity", &json!({ "turns": [] }));
    let unknown = session("consultation", &json!({ "turns": [] }));
    let answer = Target::simulated(&server).post(&json!({
        "format": FORMAT,
        "records": [whole.clone(), unknown],
    }));
    assert_eq!(outcomes(&answer), ["stored", "later unknown_record"]);
    assert_eq!(server.records(), [whole]);
}

#[test]
fn a_version_of_a_session_file_is_stored_by_its_key_and_one_without_contents_is_refused() {
    let server = YardServer::accepting();
    let whole = session("activity", &json!({ "turns": [] }));
    let mut lacking = session("activity", &json!({}));
    lacking["version"]
        .as_object_mut()
        .unwrap()
        .remove("contents");
    let answer = Target::simulated(&server).post(&json!({
        "format": FORMAT,
        "records": [whole.clone(), lacking],
    }));
    assert_eq!(outcomes(&answer), ["stored", "refused invalid_record"]);
    assert_eq!(server.records(), [whole]);
}

#[test]
fn a_version_of_git_yaml_is_stored_by_its_key_and_one_without_contents_is_refused() {
    let server = YardServer::accepting();
    let whole = git(&json!({ "format": "yardgit/1", "head": "0d1e2f3a" }));
    let mut lacking = git(&json!({}));
    lacking["version"]
        .as_object_mut()
        .unwrap()
        .remove("contents");
    let answer = Target::simulated(&server).post(&json!({
        "format": FORMAT,
        "records": [whole.clone(), lacking],
    }));
    assert_eq!(outcomes(&answer), ["stored", "refused invalid_record"]);
    assert_eq!(server.records(), [whole]);
    let again = Target::simulated(&server).post(&one(&server.records()[0]));
    assert_eq!(outcomes(&again), ["held"]);
}

#[test]
fn a_record_that_lacks_a_field_of_its_kind_is_refused_and_one_that_holds_them_all_is_stored() {
    let server = YardServer::accepting();
    let key = || Key::mint().to_string();
    let whole = record(&key(), &key(), "a");
    let mut records = vec![whole.clone()];
    for field in ["stage", "block", "kind", "id"] {
        let mut lacking = record(&key(), &key(), "a");
        lacking.as_object_mut().unwrap().remove(field);
        records.push(lacking);
    }
    let mut malformed = session("activity", &json!({ "turns": [] }));
    malformed["kind"] = json!(7);
    records.push(malformed);
    records.push(session("tokens", &Value::Null));
    records.push(git(&json!("not an object")));
    let mut keyless_log = git(&json!({}));
    keyless_log.as_object_mut().unwrap().remove("yardLog");
    records.push(keyless_log);
    let answer = Target::simulated(&server).post(&json!({ "format": FORMAT, "records": records }));
    let mut expected = vec!["stored"];
    expected.extend(["refused invalid_record"; 8]);
    assert_eq!(outcomes(&answer), expected);
    assert_eq!(server.records(), [whole]);
}
