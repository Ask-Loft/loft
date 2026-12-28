//! The person's comments sent from the page on a block that waits on them (the Feature "Comment
//! on a block that waits"): recorded with the person, the time and the channel `page`, leaving the
//! block waiting, and refused, changing nothing, once the block no longer waits.

use serde_json::{Value, json};

use super::tree;
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, BRANCH, Yard, block};
use crate::yard::assembly::{assembly, gate_states, gated, started};

/// The page's comment `text` on the block `id` of the branch's Yard Log.
pub fn comment(yard: &Yard, id: &str, text: &str) -> Value {
    json!({ "tree": tree(&yard.scratch), "branch": BRANCH, "block": id, "text": text })
}

/// `yard`'s page server, serving its tree.
pub fn served(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

#[test]
fn a_comment_sent_from_the_page_is_recorded_with_the_person_and_the_channel_page_and_leaves_the_block_waiting()
 {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--send"]);
    let served = served(&yard);
    let before = yard.read("s1", &[]);
    let revision = before["revision"].as_u64().unwrap();
    let sent = served.post_as_page("/api/comment", &comment(&yard, "q1", "Why not both?"));
    assert_eq!(sent.status, 200, "{}", sent.json());
    assert_eq!(sent.json()["outcome"], "commented");
    let read = yard.read("s1", &[]);
    assert_eq!(read["revision"], revision + 1);
    let asked = block(&read, "q1");
    assert!(asked.get("answer").is_none(), "{asked}");
    let [made] = &asked["comments"].as_array().unwrap()[..] else {
        panic!("{asked}");
    };
    assert_eq!(made["text"], "Why not both?");
    assert_eq!(made["channel"], "page");
    assert_eq!(made["act"]["by"]["name"], "Ada Reader");
    assert_eq!(made["act"]["by"]["email"], "ada@example.com");
    assert!(made["act"]["at"].is_string(), "{made}");
    assert_ne!(made["key"], asked["key"]);
    assert_eq!(sent.json()["comment"]["key"], made["key"]);
    assert_eq!(sent.json()["comment"]["block"], asked["key"]);
    assert_eq!(read["submissions"], before["submissions"]);
}

#[test]
fn a_read_gives_each_comment_on_a_block_in_the_order_the_person_sent_them() {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--send"]);
    let served = served(&yard);
    for text in ["First.", "Second."] {
        let sent = served.post_as_page("/api/comment", &comment(&yard, "q1", text));
        assert_eq!(sent.status, 200, "{}", sent.json());
    }
    let read = yard.read("s1", &[]);
    let texts: Vec<&str> = (block(&read, "q1")["comments"].as_array().unwrap().iter())
        .map(|made| made["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["First.", "Second."]);
}

#[test]
fn a_comment_on_a_block_answered_elsewhere_first_is_refused_saying_so_and_changes_no_file() {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--send"]);
    let served = served(&yard);
    yard.answer("s1", r#"[{"block": "q1", "labels": ["Bottom"]}]"#);
    let before = snapshot(&yard.scratch.0);
    let refused = served.post_as_page("/api/comment", &comment(&yard, "q1", "Why?"));
    assert_eq!(refused.status, 409);
    let document = refused.json();
    assert_eq!(document["outcome"], "refused", "{document}");
    let message = document["errors"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("answered in the terminal first"),
        "{message}"
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_comment_of_blanks_alone_is_refused_and_changes_no_file() {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--send"]);
    let served = served(&yard);
    let before = snapshot(&yard.scratch.0);
    let refused = served.post_as_page("/api/comment", &comment(&yard, "q1", "  \n "));
    assert_eq!(refused.status, 409, "{}", refused.json());
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_gate_whose_approval_is_commented_on_stays_waiting_on_the_person() {
    let yard = started();
    let sent = yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    assert_eq!(sent["outcome"], "written", "{sent}");
    let served = served(&yard);
    let before = assembly(&yard);
    let made = served.post_as_page("/api/comment", &comment(&yard, "intent", "Why L?"));
    assert_eq!(made.status, 200, "{}", made.json());
    let after = assembly(&yard);
    assert_eq!(gate_states(&after), gate_states(&before));
    assert_eq!(after["state"], before["state"]);
    assert_eq!(after["station"], before["station"]);
    let read = yard.read("s1", &[]);
    assert!(block(&read, "intent").get("outcome").is_none());
}
