//! `loft yard backfill`: what Yard Log held before connected mode was turned on goes into the
//! outbox, from every Yard Log of the tree, for the Yard Server connected mode sends to.

mod left_out;
#[cfg(unix)]
mod links;
mod off;
mod person;
mod taken_back;
mod unwritten;
mod waiting;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use software_plant::YardServer;

use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, HEAD, Yard, document, on_head};
use crate::common::{stderr, stdout};
use crate::yard::connected::mode::{
    self, STAGE_BATCH, connected, entries, flush, notes, outbox, pairs, run, write_directly,
};
use crate::yard::connected::sign_in::{addresses, remote, set, signed_in};

/// An address no test sends to.
const ADDRESS: &str = "http://127.0.0.1:1";

/// `loft yard backfill` under `variables`: its exit status and its document.
fn backfill(yard: &Yard, variables: &[(&'static str, String)]) -> (Option<i32>, Value) {
    let output = run(yard, &["backfill"], variables);
    (output.status.code(), document("backfill", &output))
}

/// What `loft yard backfill` says to a person for [`ADDRESS`], line by line, exiting 0.
fn said(yard: &Yard) -> Vec<String> {
    said_for(yard, ADDRESS)
}

/// As [`said`], for the address `endpoint`.
fn said_for(yard: &Yard, endpoint: &str) -> Vec<String> {
    let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
    let variables = connected(endpoint);
    let output = command
        .envs(pairs(&variables))
        .args(["yard", "backfill"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    stdout(&output).lines().map(str::to_owned).collect()
}

/// Writes, with connected mode off, the Yard Log of `branch`: the stage `build` and two notes.
fn written_on(yard: &mut Yard, branch: &str) {
    yard.git = on_head(branch).committed(HEAD, &[]);
    write_directly(yard, STAGE_BATCH, &[]);
    write_directly(yard, &notes(2), &[]);
}

/// A repository on [`BRANCH`] whose Yard Log was [`written_on`] it: five versions, those of its
/// three blocks, of `git.yaml` and of the passport.
fn written() -> Yard {
    let mut yard = Yard::new();
    written_on(&mut yard, BRANCH);
    yard
}

/// The id of each block's version waiting in the outbox, and the kind of each other record.
fn waiting(yard: &Yard) -> Vec<String> {
    let entries = entries(yard);
    let of = |entry: &Value| {
        let record = &entry["record"];
        let id = record["id"].as_str().or(record["record"].as_str());
        id.unwrap().to_owned()
    };
    let mut waiting: Vec<String> = entries.iter().map(of).collect();
    waiting.sort();
    waiting
}

/// The key of each version among `records`, each once.
fn version_keys(records: &[Value]) -> BTreeSet<String> {
    mode::version_keys(records).into_iter().collect()
}

#[test]
fn what_was_written_with_connected_mode_off_reaches_yard_server_once_through_a_backfill() {
    let yard = written();
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    assert_eq!(entries(&yard), Vec::<Value>::new());
    let (code, first) = backfill(&yard, &variables);
    assert_eq!((code, &first["outcome"]), (Some(0), &json!("put")));
    assert_eq!(first["endpoint"], server.url());
    assert_eq!(
        (&first["yardLogs"], &first["put"], &first["leftOut"]),
        (&json!(1), &json!(5), &json!([]))
    );
    assert_eq!(server.requests().len(), 0, "a backfill sends nothing");
    assert_eq!(waiting(&yard), ["build", "git", "n1", "n2", "root"]);
    let (_, sent) = flush(&yard, &variables);
    assert_eq!(sent["sent"], 5);
    let held = version_keys(&server.records());
    assert_eq!(held.len(), 5);
    let read = yard.read("s1", &[]);
    for block in read["stages"][0]["blocks"].as_array().unwrap() {
        assert!(held.contains(block["version"]["key"].as_str().unwrap()));
    }
    // Again: each version is answered as held, and none is stored twice.
    let (_, second) = backfill(&yard, &variables);
    assert_eq!(second["put"], 5);
    let (_, again) = flush(&yard, &variables);
    assert_eq!(again["sent"], 5);
    assert_eq!(server.records().len(), 5);
    assert_eq!(entries(&yard), Vec::<Value>::new());
}

#[test]
fn a_second_backfill_puts_the_same_entries() {
    let yard = written();
    let variables = connected(ADDRESS);
    let first = backfill(&yard, &variables);
    let put = snapshot(&outbox(&yard));
    assert_eq!(put.len(), 5);
    assert_eq!(backfill(&yard, &variables), first);
    assert_eq!(snapshot(&outbox(&yard)), put);
}

#[test]
fn a_backfill_puts_each_branch_s_yard_log_the_closed_one_too_and_leaves_every_file() {
    let mut yard = Yard::new();
    for branch in ["feat/closed", "feat/other", BRANCH] {
        written_on(&mut yard, branch);
        if branch == "feat/closed" {
            let closed = yard.run(&["close", "--session", "s1"]);
            assert_eq!(document("close", &closed)["outcome"], "closed");
        }
    }
    let before = snapshot(&yard.scratch.0.join(".yard"));
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!(
        (code, &done["yardLogs"], &done["leftOut"]),
        (Some(0), &json!(3), &json!([]))
    );
    assert_eq!(snapshot(&yard.scratch.0.join(".yard")), before);
    let entries = entries(&yard);
    assert_eq!(done["put"], json!(entries.len()));
    // Each Yard Log gives its three blocks, its `git.yaml` and its passport.
    let mut each = BTreeMap::<&str, usize>::new();
    for entry in &entries {
        *each
            .entry(entry["record"]["yardLog"].as_str().unwrap())
            .or_default() += 1;
    }
    assert_eq!(each.values().copied().collect::<Vec<_>>(), [5, 5, 5]);
}

#[test]
fn the_yard_log_of_a_branch_below_the_folder_of_a_removed_one_s_is_put_too() {
    let mut yard = Yard::new();
    for branch in ["fix", "fix/login"] {
        written_on(&mut yard, branch);
    }
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!(
        (code, &done["yardLogs"], &done["put"], &done["leftOut"]),
        (Some(0), &json!(2), &json!(10), &json!([]))
    );
}

#[test]
fn a_backfill_puts_entries_for_the_yard_server_the_kept_sign_in_covers_and_asks_it_nothing() {
    let remote = remote();
    let yard = signed_in(&remote);
    write_directly(&yard, STAGE_BATCH, &[]);
    let yard = set(yard, "true");
    let (code, done) = backfill(&yard, &[]);
    assert_eq!((code, &done["outcome"]), (Some(0), &json!("put")));
    assert_eq!(done["endpoint"], remote.companion("yard"));
    assert_eq!(addresses(&yard), [remote.companion("yard")]);
    assert_eq!(remote.requests().len(), 0);
}

#[test]
fn with_no_yard_log_a_backfill_puts_nothing_and_says_so() {
    let yard = Yard::new();
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &done["outcome"]), (Some(0), &json!("put")));
    assert_eq!(
        (&done["yardLogs"], &done["put"], &done["leftOut"]),
        (&json!(0), &json!(0), &json!([]))
    );
    assert_eq!(done["takenBack"], 0);
    assert_eq!(said(&yard), ["No Yard Log under .yard/: nothing to put"]);
    assert!(!outbox(&yard).exists());
}

#[test]
fn a_backfill_tells_a_person_what_it_put_for_which_address_and_that_a_flush_sends_it() {
    let yard = written();
    assert_eq!(
        said(&yard),
        [format!(
            "Put 5 entries of 1 Yard Log into the outbox for {ADDRESS}; `loft yard flush` sends them"
        )]
    );
}

#[test]
fn a_person_reads_the_address_with_no_control_character() {
    let lines = said_for(&written(), "http://127.0.0.1:1/\u{1b}[2J");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains(r" for http://127.0.0.1:1/\u{1b}[2J; "),
        "{lines:?}"
    );
    assert!(!lines[0].contains(char::is_control), "{lines:?}");
}
