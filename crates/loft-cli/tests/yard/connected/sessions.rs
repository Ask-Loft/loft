//! A session's activity file and totals file on their way to Yard Server: put into the outbox by
//! the write of Yard Log that saves them, and taken, sent and settled as a block's versions are.

use std::fs;

use serde_json::{Value, json};
use software_plant::YardServer;
use yardlog::record::keys::{VersionKey, YardLogKey};

use crate::common::yard::events::{event, open, post, session_file, tokens};
use crate::common::yard::{BRANCH, Yard, document};
use crate::yard::connected::mode::{
    connected, entries, flush, flush_record, keys, readdress, records_sent, run, write,
};

/// A note of the stage `shape`, which [`open`] writes.
const NOTE: &str = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "N"}]"#;

/// A turn of session `s1`'s main agent with a stretch of plan mode, posted to `served`'s page
/// server, so that the session's activity file holds it.
fn a_turn_in_plan_mode(yard: &Yard, served: &crate::common::served::Served) {
    post(
        served,
        &[
            event(yard, "turn.start", 0, &json!({})),
            event(yard, "plan.start", 1, &json!({})),
            event(yard, "plan.end", 2, &json!({})),
            event(yard, "turn.end", 3, &json!({})),
        ],
    );
    let activity = session_file(yard, "activity", "s1").expect("the activity file");
    assert!(activity.contains("plan:\n"), "{activity}");
}

/// The records of versions of session files among `records`.
fn sessions_of(records: &[Value]) -> Vec<&Value> {
    records
        .iter()
        .filter(|record| record["record"] == "session")
        .collect()
}

#[test]
fn a_stretch_of_plan_mode_reaches_yard_server_with_the_next_write_as_the_folder_holds_it() {
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    let (yard, page) = open();
    a_turn_in_plan_mode(&yard, &page);
    let written = write(&yard, NOTE, &variables);
    assert_eq!(written.status.code(), Some(0));
    let (code, flushed) = flush(&yard, &variables);
    assert_eq!(code, Some(0), "{flushed}");
    let stored = server.records();
    let sessions = sessions_of(&stored);
    assert_eq!(sessions.len(), 1, "{stored:?}");
    let activity = sessions[0];
    assert_eq!(
        (&activity["kind"], &activity["session"]),
        (&json!("activity"), &json!("s1"))
    );
    let folder = fs::read(yard.folder(BRANCH).join("activity/s1.yaml")).unwrap();
    let expected = yardlog::connected::batch::session_record(
        YardLogKey::mint(),
        "s1",
        "activity",
        VersionKey::mint(),
        &folder,
    )
    .unwrap();
    let expected: Value = serde_json::from_str(&expected).unwrap();
    assert_eq!(
        activity["version"]["contents"],
        expected["version"]["contents"]
    );
    assert_eq!(
        activity["version"]["contents"]["plan"][0]["started"],
        "2026-01-01T10:00:01Z"
    );
}

#[test]
fn a_session_s_entries_and_a_block_s_go_together_in_the_order_of_their_keys_and_leave_the_outbox() {
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    let (yard, page) = open();
    a_turn_in_plan_mode(&yard, &page);
    write(&yard, NOTE, &variables);
    let waiting = keys(&yard);
    assert_eq!(
        waiting.len(),
        2,
        "the note's version and the activity file's"
    );
    flush(&yard, &variables);
    let sent = records_sent(&server);
    assert_eq!(sent.len(), 1, "one batch");
    let order: Vec<&str> = sent[0]
        .iter()
        .map(|record| record["version"]["key"].as_str().unwrap())
        .collect();
    assert_eq!(order, waiting);
    assert_eq!(
        sent[0]
            .iter()
            .map(|record| record["record"].clone())
            .collect::<Vec<_>>(),
        [json!("version"), json!("session")]
    );
    assert_eq!(keys(&yard), Vec::<String>::new());
}

#[test]
fn a_session_s_entry_yard_server_will_take_later_stays_and_is_marked() {
    let (yard, page) = open();
    a_turn_in_plan_mode(&yard, &page);
    write(&yard, NOTE, &connected("http://127.0.0.1:1"));
    let session = entries(&yard)
        .into_iter()
        .find(|entry| entry["record"]["record"] == "session")
        .unwrap();
    let key = session["record"]["version"]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let server = YardServer::putting_off(&[(&key, "unknown_record")]);
    readdress(&yard, &server.url());
    let (_, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!(flushed["later"], 1, "{flushed}");
    assert_eq!(keys(&yard), std::slice::from_ref(&key));
    let later = flush_record(&yard, &server.url())["later"].to_string();
    assert!(later.contains(&key), "{later}");
}

#[test]
fn loft_yard_status_counts_the_entries_of_session_files_with_the_others() {
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    let (yard, page) = open();
    a_turn_in_plan_mode(&yard, &page);
    write(&yard, NOTE, &variables);
    let status = document("status", &run(&yard, &["status"], &variables));
    assert_eq!(status["waiting"]["forAddress"], 2, "{status}");
}

#[test]
fn the_tokens_loft_yard_usage_records_reach_yard_server_with_the_next_write() {
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    let yard = Yard::new();
    let review = r#"[
      {"id": "review", "kind": "stage", "title": "Review", "status": "active"},
      {"id": "r1", "kind": "task", "stage": "review", "title": "Codex review", "state": "active",
       "assignee": {"host": "codex", "session": "t1"}}
    ]"#;
    yard.write("s1", review, &[]);
    let run_file = yard.scratch.home().join("usage.json");
    let usage = json!({ "host": "codex", "session": "t1", "task": "r1", "requests": [{
        "eventId": "e1", "model": "gpt-astra", "at": "2026-01-01T10:00:05Z",
        "tokens": tokens(7, 0, 0, 1),
    }]});
    fs::write(&run_file, usage.to_string()).unwrap();
    let recorded = run(
        &yard,
        &["usage", "--input", &run_file.display().to_string()],
        &[],
    );
    assert_eq!(recorded.status.code(), Some(0));
    write(
        &yard,
        r#"[{"id": "n1", "kind": "note", "stage": "review", "markdown": "N"}]"#,
        &variables,
    );
    flush(&yard, &variables);
    let stored = server.records();
    let tokens = sessions_of(&stored)
        .into_iter()
        .find(|record| record["kind"] == "tokens")
        .expect("the run's totals file");
    assert_eq!(tokens["session"], "codex~t1");
    assert_eq!(tokens["version"]["contents"]["tokens"]["input"], 7);
}

/// Claude Code totals of session `s2` as a page server wrote them before totals files named
/// their format.
const OLDER_TOTALS: &str = "session: s2
host: claude-code
firstEnded: 2026-01-01T10:00:01Z
lastEnded: 2026-01-01T10:00:02Z
tokens:
  input: 5
  cacheRead: 0
  cacheWrite: 0
  output: 1
";

#[test]
fn a_totals_file_loft_yard_upgrade_rewrites_reaches_yard_server_and_a_second_run_puts_nothing() {
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    let yard = Yard::new();
    yard.write("s1", crate::common::yard::ASK, &[]);
    let folder = yard.folder(BRANCH).join("tokens");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("s2.yaml"), OLDER_TOTALS).unwrap();
    let upgraded = run(&yard, &["upgrade"], &variables);
    assert_eq!(upgraded.status.code(), Some(0));
    assert_eq!(keys(&yard).len(), 1, "the rewritten totals file");
    assert_eq!(run(&yard, &["upgrade"], &variables).status.code(), Some(0));
    assert_eq!(keys(&yard).len(), 1, "a second run rewrites nothing");
    flush(&yard, &variables);
    let stored = server.records();
    let tokens = sessions_of(&stored)[0];
    assert_eq!(
        (&tokens["kind"], &tokens["session"]),
        (&json!("tokens"), &json!("s2"))
    );
    assert_eq!(tokens["version"]["contents"]["format"], "yardtokens/2");
}
