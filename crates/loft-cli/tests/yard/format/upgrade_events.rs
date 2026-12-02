//! `loft yard upgrade` over the machine's event logs: in each Codex event, whichever Yard Log it
//! counts toward, each zero cache-write count no verified API-key account reported moves under
//! `usageSource.reported`, so that replaying the log gives the totals the upgrade wrote, and each
//! line keeps its event identity, so that a retry of the original event is still recognized.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::{ASK, BRANCH, Yard};
use crate::yard::codex::cachewrite::request;
use crate::yard::format::upgrade::upgrade;
use crate::yard::serve::events::{event, log, post, session_file};

const FORMAT: &str = "format: yardtokens/2\n";

/// A Codex request as an adapter that did not classify cache writes posted it, under `id`, with
/// `account` as its source's account where it gives one and `write` cache writes.
fn legacy(yard: &Yard, second: u32, id: &str, account: Option<&str>, write: u64) -> Value {
    let source = account.map(|account| json!({ "account": account }));
    let mut row = request(yard, second, source, Some(write));
    row["eventId"] = json!(id);
    row
}

/// The Codex session's event log on the machine.
fn events_path(yard: &Yard) -> PathBuf {
    yard.scratch.home().join(".yard/events/codex~s1.jsonl")
}

fn lines(yard: &Yard) -> Vec<Value> {
    log(yard, "codex~s1")
}

/// The live copy of the Codex session's totals file, which its events wrote.
fn tokens(yard: &Yard) -> PathBuf {
    yard.live(BRANCH).join("tokens/codex~s1.yaml")
}

fn totals(yard: &Yard) -> String {
    session_file(yard, "tokens", "codex~s1").unwrap()
}

/// A Codex session's events posted and counted, as a page server that did not classify cache
/// writes counted them, and the page server stopped; its totals file left in the current totals
/// format where `keep_format` says so, else in the first.
fn legacy_session(rows: impl Fn(&Yard) -> Vec<Value>, keep_format: bool) -> Yard {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--host", "codex", "--send"]);
    let served = Served::start(&yard, &["--tree", yard.scratch.0.to_str().unwrap()]);
    let reply = post(&served, &rows(&yard));
    assert_eq!(reply["rejected"], json!([]));
    drop(served);
    if !keep_format {
        let first = totals(&yard).replacen(FORMAT, "", 1);
        fs::write(tokens(&yard), first).unwrap();
    }
    yard
}

/// Two requests whose zero cache writes no verified API-key account reported.
fn unclassified(yard: &Yard) -> Vec<Value> {
    vec![
        legacy(yard, 1, "one", Some("chatgpt"), 0),
        legacy(yard, 2, "two", None, 0),
    ]
}

#[test]
fn each_unverified_zero_moves_under_its_source_and_keeps_its_event_identity() {
    let yard = legacy_session(
        |yard| {
            let mut rows = unclassified(yard);
            rows.push(legacy(yard, 3, "three", Some("chatgpt"), 4));
            rows.push(legacy(yard, 4, "four", Some("apiKey"), 0));
            rows
        },
        false,
    );
    let before = lines(&yard);
    upgrade(&yard);
    let after = lines(&yard);
    assert_eq!(after.len(), before.len());
    for (was, line) in before.iter().zip(&after) {
        assert_eq!(line["eventId"], was["eventId"]);
        assert_eq!(line["eventDigest"], was["eventDigest"]);
    }
    let reported = json!({"cacheWrite":0});
    assert!(after[0]["tokens"].get("cacheWrite").is_none());
    assert_eq!(
        after[0]["usageSource"],
        json!({"account":"chatgpt","reported":reported})
    );
    assert!(after[1]["tokens"].get("cacheWrite").is_none());
    assert_eq!(after[1]["usageSource"], json!({ "reported": reported }));
    assert_eq!(after[2], before[2], "a positive count stays where it is");
    assert_eq!(
        after[3], before[3],
        "an API-key account's zero stays measured"
    );
    let mut moved = after[0].clone();
    moved["tokens"]["cacheWrite"] = json!(0);
    moved["usageSource"] = json!({"account":"chatgpt"});
    assert_eq!(moved, before[0], "nothing else of the line changed");
}

/// Upgrades `yard`, whose last request ended at second 2, and checks that the page server,
/// replaying the session's events, writes the totals the upgrade wrote.
fn replay_gives_what_the_upgrade_wrote(yard: &Yard) {
    upgrade(yard);
    let written = totals(yard);
    assert!(written.starts_with(FORMAT), "{written}");
    let served = Served::start(yard, &[]);
    // A request that adds nothing but its time makes the page server write the totals it
    // replayed.
    let nothing = json!({"input":0,"cacheRead":0,"output":0});
    let mut idle = event(
        yard,
        "request",
        5,
        &json!({"host":"codex","model":"fixture"}),
    );
    idle["tokens"] = nothing;
    post(&served, &[idle]);
    let replayed = totals(yard);
    let expected = written.replace(
        "lastEnded: 2026-01-01T10:00:02Z",
        "lastEnded: 2026-01-01T10:00:05Z",
    );
    assert_eq!(replayed, expected);
}

#[test]
fn replaying_the_session_after_the_upgrade_gives_the_totals_it_wrote() {
    replay_gives_what_the_upgrade_wrote(&legacy_session(unclassified, false));
}

#[test]
fn a_scope_with_a_zero_and_a_positive_cache_write_is_upgraded_as_replay_counts_it() {
    let yard = legacy_session(
        |yard| {
            vec![
                legacy(yard, 1, "one", Some("chatgpt"), 0),
                legacy(yard, 2, "two", Some("chatgpt"), 4),
            ]
        },
        false,
    );
    replay_gives_what_the_upgrade_wrote(&yard);
    let written = totals(&yard);
    assert!(
        written.contains("tokens:\n  input: 140\n  cacheRead: 60\n  cacheWrite: 4\n  output: 10\n  partial:\n    - cacheWrite\n"),
        "{written}"
    );
}

#[test]
fn a_retry_of_an_original_event_is_still_recognized_after_the_upgrade() {
    let yard = legacy_session(unclassified, false);
    upgrade(&yard);
    let written = totals(&yard);
    let served = Served::start(&yard, &[]);
    let retry = legacy(&yard, 1, "one", Some("chatgpt"), 0);
    let reply = post(&served, &[retry]);
    assert_eq!(reply["rejected"], json!([]));
    assert_eq!(lines(&yard).len(), 2);
    assert_eq!(totals(&yard), written);
    let conflicting = legacy(&yard, 1, "one", Some("chatgpt"), 9);
    let reply = post(&served, &[conflicting]);
    assert_eq!(reply["rejected"][0]["index"], 0);
}

/// A Codex session's unverified zeros posted to a page server that did not move them, its
/// totals file left in the current totals format as that page server wrote it.
fn current_session() -> Yard {
    legacy_session(unclassified, true)
}

#[test]
fn the_events_of_a_session_whose_totals_are_in_the_current_format_are_moved_and_its_totals_counted_again()
 {
    let yard = current_session();
    assert!(totals(&yard).contains("cacheWrite: 0"));
    let (code, result) = upgrade(&yard);
    assert_eq!(code, Some(0));
    let counted = json!([{"branch":crate::common::yard::BRANCH,"host":"codex","session":"s1"}]);
    assert_eq!(result["classified"], counted);
    for line in lines(&yard) {
        assert!(line["tokens"].get("cacheWrite").is_none(), "{line}");
        assert_eq!(line["usageSource"]["reported"], json!({"cacheWrite":0}));
    }
    let written = totals(&yard);
    assert!(!written.contains("cacheWrite: 0"), "{written}");
}

#[test]
fn a_totals_file_in_the_current_format_counted_from_unmoved_events_is_written_as_replay_counts_it()
{
    replay_gives_what_the_upgrade_wrote(&current_session());
}

#[test]
fn a_totals_file_whose_events_an_earlier_upgrade_moved_is_counted_again_without_the_zero() {
    let yard = current_session();
    let path = events_path(&yard);
    let mut moved = String::new();
    for mut line in lines(&yard) {
        line["tokens"].as_object_mut().unwrap().remove("cacheWrite");
        line["usageSource"]["reported"] = json!({"cacheWrite":0});
        moved.push_str(&line.to_string());
        moved.push('\n');
    }
    fs::write(&path, &moved).unwrap();
    let (code, result) = upgrade(&yard);
    assert_eq!(code, Some(0));
    assert_eq!(result["classified"][0]["session"], "s1", "{result}");
    assert_eq!(fs::read_to_string(&path).unwrap(), moved);
    let written = totals(&yard);
    assert!(!written.contains("cacheWrite: 0"), "{written}");
}

#[test]
fn a_totals_file_replay_gives_byte_for_byte_is_not_written_again() {
    let yard = current_session();
    upgrade(&yard);
    let path = tokens(&yard);
    let first = fs::read(&path).unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let (code, result) = upgrade(&yard);
    assert_eq!(code, Some(0));
    assert_eq!(result["classified"], json!([]));
    assert!(result.get("totalsLeft").is_none(), "{result}");
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
}

#[test]
fn a_second_run_moves_no_event() {
    let yard = current_session();
    upgrade(&yard);
    let path = events_path(&yard);
    let first = fs::read(&path).unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    upgrade(&yard);
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
}

#[test]
fn while_a_page_server_runs_a_session_s_events_are_left_as_they_were() {
    let yard = current_session();
    let path = events_path(&yard);
    let before = fs::read(&path).unwrap();
    let served = Served::start(&yard, &[]);
    let (code, result) = upgrade(&yard);
    assert_eq!(code, Some(0));
    assert_eq!(result["totalsLeft"]["port"], served.port);
    assert_eq!(fs::read(&path).unwrap(), before);
    drop(served);
    upgrade(&yard);
    assert_ne!(
        fs::read(&path).unwrap(),
        before,
        "a run after it stops moves them"
    );
}

#[test]
fn while_another_process_holds_the_page_server_s_lock_unnamed_events_and_totals_are_left() {
    let yard = current_session();
    let path = events_path(&yard);
    let (events, current) = (fs::read(&path).unwrap(), totals(&yard));
    let home = yard.scratch.home().join(".yard");
    fs::remove_file(home.join("server.json")).unwrap();
    let held = yardlog_store::lock::lock(&home.join("server.lock")).unwrap();
    let (code, result) = upgrade(&yard);
    assert_eq!(code, Some(0));
    assert!(result["totalsLeft"].get("port").is_none(), "{result}");
    let reason = result["totalsLeft"]["reason"].as_str().unwrap();
    assert!(reason.contains("server.lock"), "{reason}");
    assert_eq!(fs::read(&path).unwrap(), events);
    assert_eq!(totals(&yard), current);
    drop(held);
    upgrade(&yard);
    assert_ne!(
        fs::read(&path).unwrap(),
        events,
        "a run after it lets go moves them"
    );
}

#[test]
fn the_events_of_a_codex_session_are_moved_whichever_tree_they_count_toward_and_others_kept() {
    let yard = Yard::new();
    let events = yard.scratch.home().join(".yard/events");
    fs::create_dir_all(&events).unwrap();
    let codex = legacy(&yard, 1, "one", Some("chatgpt"), 0);
    let mut claude = codex.clone();
    claude["host"] = json!("claude-code");
    fs::write(events.join("codex~elsewhere.jsonl"), format!("{codex}\n")).unwrap();
    let other = format!("{claude}\n");
    fs::write(events.join("claude-code~elsewhere.jsonl"), &other).unwrap();
    let (code, _) = upgrade(&yard);
    assert_eq!(code, Some(0));
    let moved = fs::read_to_string(events.join("codex~elsewhere.jsonl")).unwrap();
    let moved: Value = serde_json::from_str(moved.trim_end()).unwrap();
    assert!(moved["tokens"].get("cacheWrite").is_none(), "{moved}");
    assert_eq!(moved["usageSource"]["reported"], json!({"cacheWrite":0}));
    let kept = fs::read_to_string(events.join("claude-code~elsewhere.jsonl")).unwrap();
    assert_eq!(kept, other, "a line of another host keeps its bytes");
}

#[test]
fn the_events_of_a_codex_session_of_a_closed_yard_log_are_moved_and_its_totals_left() {
    let yard = legacy_session(unclassified, false);
    yard.run(&["close", "--session", "s1"]);
    let written = totals(&yard);
    let (code, _) = upgrade(&yard);
    assert_eq!(code, Some(0));
    for line in lines(&yard) {
        assert!(line["tokens"].get("cacheWrite").is_none(), "{line}");
        assert_eq!(line["usageSource"]["reported"], json!({"cacheWrite":0}));
    }
    assert_eq!(totals(&yard), written);
}
