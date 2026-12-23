//! `loft yard flush` with a kept sign-in: which addresses it sends to, whatever repository it runs
//! in, and the token it sends with, refreshed where it has expired and asked for only where an
//! entry may go.

use std::fs;

use serde_json::{Value, json};
use software_plant::YardServer;
use software_plant::remote::{Remote, document_address};
use software_plant::yard_server::{Behavior, TOKEN};

use super::{
    SETTING, batches, bearers, before, covered, kept, set, sign_in, token_requests, waiting,
};
use crate::common::Scratch;
use crate::common::remote::signed_in::{granted_over, keep, real_now, sign_ins_file};
use crate::common::yard::{Yard, document};
use crate::yard::connected::mode::{
    STAGE_BATCH, come_back_after, connected, dated, entries, flush, flush_json, held, keys, notes,
    outbox, put_off_record, write,
};

/// The access token the sign-in to `remote` keeps for its Yard Server.
fn kept_token(yard: &Yard, remote: &Remote) -> String {
    let token = &kept(yard, remote)["resources"][0]["accessToken"];
    token.as_str().unwrap().to_owned()
}

#[test]
fn a_flush_sends_with_the_token_of_the_yard_server_and_not_that_of_the_remote() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    covered(&yard, &[&remote], 3600);
    waiting(&yard, &remote, 1);
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(remote.records("yard").len(), 1);
    assert_eq!(entries(&yard).len(), 0);
    let sign_in = kept(&yard, &remote);
    assert_eq!(bearers(&remote), [kept_token(&yard, &remote)]);
    assert_ne!(
        sign_in["accessToken"],
        sign_in["resources"][0]["accessToken"]
    );
    assert_eq!(token_requests(&remote), 0, "the token has not expired");
}

#[test]
fn a_trailing_slash_of_the_sign_in_s_yard_server_is_no_part_of_the_address_paused_or_sent_to() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let bare = remote.companion("yard");
    let mut sign_in = granted_over(&remote, &["yard"], 3600);
    sign_in["resources"][0]["resource"] = json!(format!("{bare}/"));
    keep(&yard.scratch, &json!({ remote.address(): sign_in }));
    waiting(&yard, &remote, 1);
    let record = json!({ &bare: put_off_record("") });
    fs::write(flush_json(&yard), record.to_string()).unwrap();
    come_back_after(&yard, &bare, real_now() + 600);
    let (code, paused) = flush(&yard, &[]);
    assert_eq!((code, &paused["outcome"]), (Some(0), &json!("paused")));
    assert_eq!(remote.requests().len(), 0);
    fs::remove_file(flush_json(&yard)).unwrap();
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(bearers(&remote), [kept_token(&yard, &remote)]);
    assert_eq!(entries(&yard).len(), 0);
}

#[test]
fn an_expired_token_is_refreshed_before_the_first_batch_and_the_sign_in_kept_with_its_successor() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    covered(&yard, &[&remote], 0);
    let earlier = kept(&yard, &remote);
    waiting(&yard, &remote, 17);
    let (_, sent) = flush(&yard, &[]);
    assert_eq!(sent["sent"], 17);
    let paths: Vec<String> = remote.requests().into_iter().map(|one| one.path).collect();
    assert_eq!(paths, ["/auth/token", "/yard/batches", "/yard/batches"]);
    let later = kept(&yard, &remote);
    let token = kept_token(&yard, &remote);
    assert_eq!(bearers(&remote), [token.clone(), token]);
    assert_ne!(later["resources"], earlier["resources"]);
    assert_ne!(later["refreshToken"], earlier["refreshToken"]);
    assert_eq!(later["accessToken"], earlier["accessToken"]);
    assert_eq!(later["expiresAt"], earlier["expiresAt"]);
}

#[test]
fn a_run_with_nothing_to_send_to_the_address_asks_for_no_token() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    covered(&yard, &[&remote], 0);
    let endpoint = remote.companion("yard");
    let before = fs::read(sign_ins_file(&yard.scratch)).unwrap();
    let (code, empty) = flush(&yard, &[]);
    assert_eq!((code, &empty["outcome"]), (Some(0), &json!("empty")));
    // An entry put off less than an hour ago is none to send either.
    waiting(&yard, &remote, 1);
    let mut record = put_off_record(&keys(&yard)[0]);
    record["laterNotBefore"] = json!(dated(real_now() + 600));
    fs::write(flush_json(&yard), json!({ &endpoint: record }).to_string()).unwrap();
    let (_, put_off) = flush(&yard, &[]);
    assert_eq!(
        (&put_off["outcome"], &put_off["later"]),
        (&json!("empty"), &json!(1))
    );
    assert_eq!(remote.requests().len(), 0);
    assert_eq!(fs::read(sign_ins_file(&yard.scratch)).unwrap(), before);
}

#[test]
fn of_two_sign_ins_to_one_yard_server_the_first_by_address_that_gives_a_token_is_used() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let documents = ["a", "b"].map(|key| document_address(remote.origin(), key));
    let [mut first, second] = [0, 1].map(|_| granted_over(&remote, &["yard"], 3600));
    let keep_both = |first: &Value| {
        // The second is written first, so that the order is that of the addresses.
        let both = json!({ &documents[1]: second, &documents[0]: first });
        keep(&yard.scratch, &both);
    };
    keep_both(&first);
    waiting(&yard, &remote, 1);
    flush(&yard, &[]);
    let token = |sign_in: &Value| sign_in["resources"][0]["accessToken"].clone();
    assert_eq!(json!(bearers(&remote)), json!([token(&first)]));
    // The first has expired, and its refresh is refused.
    first["resources"][0]["expiresAt"] = json!("2026-01-01T00:00:00Z");
    first["refreshToken"] = json!("not-one-the-remote-issued");
    keep_both(&first);
    waiting(&yard, &remote, 1);
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["outcome"]), (Some(0), &json!("sent")));
    assert_eq!(token_requests(&remote), 1);
    assert_eq!(json!(bearers(&remote)[1]), token(&second));
    assert_eq!(remote.records("yard").len(), 2);
}

#[test]
fn the_repository_the_flush_runs_in_changes_nothing_of_what_it_sends() {
    let remote = before(Behavior::Accepting);
    let mut yard = Yard::new();
    // No manifest of the tree names the remote.
    covered(&yard, &[&remote], 3600);
    waiting(&yard, &remote, 1);
    assert_eq!(flush(&yard, &[]).1["sent"], 1);
    waiting(&yard, &remote, 1);
    yard.git = yard.git.with_config(SETTING, "false");
    assert_eq!(flush(&yard, &[]).1["sent"], 1);
    waiting(&yard, &remote, 1);
    let elsewhere = Scratch::empty();
    let output = yard
        .scratch
        .command(None, &yard.clock)
        .current_dir(&elsewhere.0)
        .args(["yard", "flush", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(document("flush", &output)["sent"], 1);
    assert_eq!(remote.records("yard").len(), 3);
}

#[test]
fn an_entry_for_an_address_no_kept_sign_in_covers_stays_in_the_outbox() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let theirs = YardServer::accepting();
    covered(&yard, &[&remote], 3600);
    write(&yard, STAGE_BATCH, &connected(&theirs.url()));
    let left = entries(&yard);
    let (code, empty) = flush(&yard, &[]);
    assert_eq!((code, &empty["outcome"]), (Some(0), &json!("empty")));
    assert_eq!(empty["remaining"], 0);
    assert_eq!(entries(&yard), left);
    assert_eq!(theirs.requests().len() + remote.requests().len(), 0);
}

#[test]
fn a_sign_in_that_covers_no_yard_server_leaves_the_flush_off() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    waiting(&yard, &remote, 1);
    for kept in [
        json!({}),
        json!({ remote.address(): granted_over(&remote, &[], 3600) }),
        json!({ remote.address(): of_another_kind(&remote) }),
    ] {
        keep(&yard.scratch, &kept);
        let (code, off) = flush(&yard, &[]);
        assert_eq!((code, &off["outcome"]), (Some(0), &json!("off")), "{kept}");
    }
    assert_eq!(entries(&yard).len(), 1);
    assert_eq!(remote.requests().len(), 0);
}

/// A sign-in to `remote` whose companion resource is of another kind than a Yard Server.
fn of_another_kind(remote: &Remote) -> Value {
    let mut sign_in = granted_over(remote, &["yard"], 3600);
    sign_in["resources"][0]["kind"] = json!("mail");
    sign_in
}

#[test]
fn with_one_of_the_two_variables_alone_a_flush_is_off_whatever_sign_ins_are_kept() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    covered(&yard, &[&remote], 3600);
    waiting(&yard, &remote, 1);
    for named in connected(&remote.companion("yard")) {
        let (code, off) = flush(&yard, std::slice::from_ref(&named));
        assert_eq!(
            (code, &off["outcome"]),
            (Some(0), &json!("off")),
            "{named:?}"
        );
    }
    assert_eq!(remote.requests().len(), 0);
}

#[test]
fn with_both_variables_a_flush_sends_to_their_address_alone_with_their_token() {
    let (mut yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let named = YardServer::accepting();
    write(&yard, STAGE_BATCH, &[]);
    sign_in(&yard, &remote, &["yard"]);
    waiting(&yard, &remote, 1);
    yard = set(yard, "true");
    let variables = connected(&named.url());
    write(&yard, &notes(1), &variables);
    let sent = |yard: &Yard| {
        let (code, sent) = flush(yard, &variables);
        assert_eq!((code, &sent["sent"]), (Some(0), &json!(1)), "{sent}");
    };
    sent(&yard);
    // The kept sign-ins are not even read.
    fs::write(sign_ins_file(&yard.scratch), "{broken").unwrap();
    write(
        &yard,
        r#"[{"id":"more","kind":"note","stage":"build","markdown":"y"}]"#,
        &variables,
    );
    sent(&yard);
    assert_eq!(held(&named), ["n1", "more"]);
    let bearer = format!("Bearer {TOKEN}");
    for request in named.requests() {
        assert_eq!(request.header("Authorization"), Some(bearer.as_str()));
    }
    assert_eq!(remote.requests().len(), 0);
    assert_eq!(entries(&yard).len(), 1);
}

#[test]
fn no_file_of_yard_holds_the_token_of_a_sign_in() {
    let (yard, remote) = (Yard::new(), before(Behavior::Failing(503)));
    covered(&yard, &[&remote], 0);
    waiting(&yard, &remote, 1);
    flush(&yard, &[]);
    let token = kept_token(&yard, &remote);
    assert_eq!(bearers(&remote), std::slice::from_ref(&token));
    let dir = yard.scratch.home().join(".yard");
    let files = [dir, outbox(&yard)]
        .into_iter()
        .flat_map(|dir| fs::read_dir(dir).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file());
    let mut read = 0;
    for path in files {
        let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
        assert!(!text.contains(&token), "{}", path.display());
        read += 1;
    }
    assert!(read > 1, "the outbox's entry and the record of the run");
    assert_eq!(batches(&remote), 1);
}
