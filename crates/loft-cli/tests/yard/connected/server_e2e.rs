//! A version an agent writes reaches Yard Server end to end: the real `loft` binary writes Yard
//! Log in connected mode and flushes the outbox, and the version Yard Server holds is the one
//! Yard Log holds, field for field, and so do where the branch stands in git and Yard Log's
//! passport. Where Yard Server
//! stores a batch and its answer is lost, the next flush sends it again and Yard Server still holds
//! one copy.

use serde_json::{Value, json};
use software_plant::YardServer;

use crate::common::yard::{BRANCH, Yard, block, document, on_head};
use crate::yard::connected::mode::{
    STAGE_BATCH, come_back_after, connected, entries, flush, flush_record, held, notes, pairs,
    readdress, write,
};

const HEAD: &str = "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00";

/// A repository on [`BRANCH`] whose head is [`HEAD`], so that a write saves `git.yaml`.
fn committed() -> Yard {
    let mut yard = Yard::new();
    yard.git = on_head(BRANCH).committed(HEAD, &[]);
    yard
}

/// `loft yard write` of `batch` as session `s1` under `variables`, the write that opens Yard Log
/// in connected mode, which saves `git.yaml` first.
fn open_connected(yard: &Yard, batch: &str, variables: &[(&'static str, String)]) {
    yard.run_with_under(&["write", "--session", "s1"], batch, &pairs(variables));
}

/// The key of the outbox's one entry of `git.yaml`.
fn git_entry(yard: &Yard) -> String {
    let git: Vec<String> = entries(yard)
        .iter()
        .filter(|entry| entry["record"]["record"] == "git")
        .map(|entry| {
            entry["record"]["version"]["key"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(git.len(), 1, "{git:?}");
    git[0].clone()
}

#[test]
fn a_note_written_by_loft_arrives_in_yard_server_as_yard_log_holds_it() {
    let yard = Yard::new();
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    write(&yard, STAGE_BATCH, &variables);
    let output = write(
        &yard,
        r#"[{"id":"n1","kind":"note","stage":"build","title":"Hello","markdown":"Two\nlines.","folded":true}]"#,
        &variables,
    );
    assert_eq!(document("write", &output)["outcome"], "written");
    flush(&yard, &variables);
    assert_eq!(held(&server), ["build", "n1"]);
    let read = yard.read("s1", &[]);
    let note = block(&read, "n1");
    let arrived = &server.records()[1];
    assert_eq!(arrived["record"], "version");
    assert_eq!(arrived["kind"], "note");
    assert_eq!(arrived["id"], "n1");
    assert_eq!(arrived["block"], note["key"]);
    assert_eq!(arrived["yardLog"], read["yardLog"]["key"]);
    let version = &arrived["version"];
    assert_eq!(version["key"], note["version"]["key"]);
    assert_eq!(version["at"], note["version"]["act"]["at"]);
    assert_eq!(version["revision"], note["version"]["act"]["revision"]);
    assert_eq!(version["by"], note["version"]["act"]["by"]);
    for field in ["title", "markdown", "folded"] {
        assert_eq!(version[field], note["version"]["body"][field], "{field}");
    }
    assert_eq!(entries(&yard), Vec::<Value>::new());
}

#[test]
fn a_batch_stored_and_unanswered_is_sent_again_by_the_next_flush_and_held_once() {
    let yard = Yard::new();
    let server = YardServer::hanging_up();
    let variables = connected(&server.url());
    write(&yard, STAGE_BATCH, &variables);
    flush(&yard, &variables);
    assert_eq!(held(&server), ["build"]);
    assert_eq!(entries(&yard).len(), 1);
    come_back_after(
        &yard,
        &server.url(),
        crate::common::remote::signed_in::real_now() - 1,
    );
    let (code, flushed) = flush(&yard, &variables);
    assert_eq!(
        (code, &flushed["outcome"]),
        (Some(1), &Value::from("failed"))
    );
    assert_eq!(server.requests().len(), 2);
    assert_eq!(held(&server), ["build"]);
    assert_eq!(server.records().len(), 1);
}

#[test]
fn where_the_branch_stands_reaches_yard_server_once_and_first_of_the_versions_of_its_write() {
    let yard = committed();
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    open_connected(&yard, STAGE_BATCH, &variables);
    write(&yard, &notes(1), &variables);
    git_entry(&yard);
    let status = yard.run_under(&["status"], &pairs(&variables));
    let waiting = &document("status", &status)["waiting"]["forAddress"];
    assert_eq!(
        waiting,
        &json!(entries(&yard).len()),
        "the entry of git.yaml counts"
    );
    flush(&yard, &variables);
    let records = server.records();
    assert_eq!(server.requests().len(), 1, "one batch takes them all");
    assert_eq!(
        records[0]["record"], "git",
        "its key comes before its write's blocks"
    );
    assert_eq!(records.iter().filter(|r| r["record"] == "git").count(), 1);
    let contents = &records[0]["version"]["contents"];
    assert_eq!(
        (&contents["branch"], &contents["head"]),
        (&json!(BRANCH), &json!(HEAD))
    );
    assert_eq!(
        records[0]["yardLog"],
        yard.read("s1", &[])["yardLog"]["key"]
    );
    assert_eq!(entries(&yard), Vec::<Value>::new());
}

#[test]
fn a_version_of_git_yaml_put_off_until_later_stays_in_the_outbox_and_is_marked() {
    let yard = committed();
    open_connected(&yard, STAGE_BATCH, &connected("http://127.0.0.1:1"));
    let key = git_entry(&yard);
    let server = YardServer::putting_off(&[(&key, "unknown_record")]);
    readdress(&yard, &server.url());
    let (_, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!(flushed["later"], 1);
    assert_eq!(git_entry(&yard), key);
    let later = &flush_record(&yard, &server.url())["later"];
    assert_eq!(later[&key], "unknown_record", "{later}");
}

/// The key of the outbox's one entry of Yard Log's passport.
fn passport_entry(yard: &Yard) -> String {
    let passports: Vec<String> = entries(yard)
        .iter()
        .filter(|entry| entry["record"]["record"] == "root")
        .map(|entry| {
            entry["record"]["version"]["key"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(passports.len(), 1, "one entry of the passport");
    passports[0].clone()
}

#[test]
fn yard_log_s_passport_reaches_yard_server_once_first_of_its_write_and_leaves_the_outbox() {
    let yard = Yard::new();
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    open_connected(&yard, STAGE_BATCH, &variables);
    write(&yard, &notes(1), &variables);
    passport_entry(&yard);
    let status = yard.run_under(&["status"], &pairs(&variables));
    let waiting = &document("status", &status)["waiting"]["forAddress"];
    assert_eq!(
        waiting,
        &json!(entries(&yard).len()),
        "the entry of the passport counts"
    );
    flush(&yard, &variables);
    let records = server.records();
    assert_eq!(server.requests().len(), 1, "one batch takes them all");
    assert_eq!(
        records[0]["record"], "root",
        "its key comes before its write's blocks"
    );
    assert_eq!(records.iter().filter(|r| r["record"] == "root").count(), 1);
    let contents = &records[0]["version"]["contents"];
    assert_eq!(
        (
            &contents["branch"],
            &contents["closed"],
            &contents["parent"]
        ),
        (&json!(BRANCH), &Value::Null, &Value::Null)
    );
    assert_eq!(contents["merged"], json!([]));
    assert_eq!(
        entries(&yard),
        Vec::<Value>::new(),
        "stored, it leaves the outbox"
    );
}

#[test]
fn a_version_of_the_passport_put_off_until_later_stays_in_the_outbox_and_is_marked() {
    let yard = Yard::new();
    open_connected(&yard, STAGE_BATCH, &connected("http://127.0.0.1:1"));
    let key = passport_entry(&yard);
    let server = YardServer::putting_off(&[(&key, "unknown_record")]);
    readdress(&yard, &server.url());
    let (_, flushed) = flush(&yard, &connected(&server.url()));
    assert_eq!(flushed["later"], 1);
    assert_eq!(passport_entry(&yard), key);
    let later = &flush_record(&yard, &server.url())["later"];
    assert_eq!(later[&key], "unknown_record", "{later}");
}
