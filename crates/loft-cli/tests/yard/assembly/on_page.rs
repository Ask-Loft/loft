//! The person's pause, resume and return of an Assembly sent from the page: each is recorded for
//! the person on the channel `page`, with no agent recording it, through the same rules as the
//! commands an agent runs for the person in the chat; one those rules refuse, or one for a branch
//! the tree is not on, changes nothing.

use serde_json::{Value, json};

use super::{assembly, specifying, started};
use crate::common::served::{Reply, Served};
use crate::common::snapshot::snapshot;
use crate::common::yard::Yard;

/// `yard`'s page server, with the request body naming its tree and branch.
fn page(yard: &Yard) -> (Served, Value) {
    let served = Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let named = json!({ "tree": tree, "branch": yard.read("s1", &[])["branch"] });
    (served, named)
}

/// Sends `named` with `extra` fields to the page server's `/api/assembly/<action>`.
fn ask(served: &Served, action: &str, named: &Value, extra: &Value) -> Reply {
    let mut body = named.clone();
    for (field, value) in extra.as_object().into_iter().flatten() {
        body[field] = value.clone();
    }
    served.post_as_page(&format!("/api/assembly/{action}"), &body)
}

#[test]
fn the_person_pauses_and_resumes_an_assembly_on_the_page_on_the_channel_page_with_no_agent() {
    let yard = started();
    let (served, named) = page(&yard);
    let paused = ask(&served, "pause", &named, &json!({"reason": "Lunch first."}));
    assert_eq!(paused.status, 200, "{}", paused.json());
    assert_eq!(paused.json()["outcome"], "paused");
    let held = assembly(&yard);
    assert_eq!(held["state"], "paused", "{held}");
    let pause = &held["pauses"][0];
    assert_eq!(pause["paused"]["channel"], "page", "{pause}");
    assert!(pause["paused"].get("recordedBy").is_none(), "{pause}");
    assert_eq!(pause["reason"], "Lunch first.");
    let resumed = ask(&served, "resume", &named, &json!({}));
    assert_eq!(resumed.status, 200, "{}", resumed.json());
    assert_eq!(resumed.json()["outcome"], "resumed");
    let lifted = assembly(&yard);
    assert_eq!(lifted["state"], "at work", "{lifted}");
    assert_eq!(lifted["pauses"][0]["resumed"]["channel"], "page");
}

#[test]
fn the_person_sends_an_assembly_back_on_the_page_with_their_reason() {
    let yard = specifying(Yard::new());
    let (served, named) = page(&yard);
    let sent_back = json!({"to": "order", "reason": "The intent is wrong."});
    let returned = ask(&served, "back", &named, &sent_back);
    assert_eq!(returned.status, 200, "{}", returned.json());
    assert_eq!(returned.json()["outcome"], "returned");
    let back = assembly(&yard);
    assert_eq!(back["station"], "order", "{back}");
    let ret = &back["returns"][0];
    assert_eq!(ret["returned"]["channel"], "page", "{ret}");
    assert_eq!(ret["reason"], "The intent is wrong.");
}

#[test]
fn a_request_the_rules_refuse_or_for_a_branch_the_tree_is_not_on_changes_nothing() {
    let yard = started();
    let (served, named) = page(&yard);
    let before = snapshot(&yard.scratch.0);
    let unpaused = ask(&served, "resume", &named, &json!({}));
    assert_eq!(unpaused.status, 409, "{}", unpaused.json());
    assert_eq!(unpaused.json()["errors"][0]["kind"], "unpaused");
    let elsewhere = ask(&served, "pause", &named, &json!({"branch": "main"}));
    assert_eq!(elsewhere.status, 409, "{}", elsewhere.json());
    assert_eq!(elsewhere.json()["errors"][0]["kind"], "inherited");
    let nowhere = ask(&served, "back", &named, &json!({"reason": "No."}));
    assert_eq!(nowhere.status, 400, "{}", nowhere.json());
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a refused request changed a file"
    );
}
