//! The notice that a prompt in Claude Code brings the agent while a Yard Server waits for a new
//! sign-in: what it says, that a session gets it once for each refused sign-in, and where none is
//! given.

use std::fs;

use serde_json::{Value, json};
use software_plant::remote::{Remote, RemoteScenario, document_address};
use software_plant::yard_server::Behavior;

use super::refused::{lapsed, refused_once, unpaused};
use super::unsigned::under;
use super::{before, covered, lapse, waiting};
use crate::common::Scratch;
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::keep;
use crate::common::yard::Yard;
use crate::common::yard::claude::{context, hook};
use crate::yard::agents::on_request::{on_request, submits};
use crate::yard::connected::mode::{flush, flush_record};

/// What the next prompt of `session` brings the agent, where it brings anything.
fn prompted(yard: &Yard, session: &str) -> Option<String> {
    let answered = hook(yard, &submits(yard, session, "Go on"), None);
    context(&answered).map(str::to_owned)
}

/// The notice for the Yard Server of `remote`, whose refused sign-ins `named` names.
fn notice(remote: &Remote, named: &str) -> String {
    format!(
        "Yard Log no longer reaches Yard Server at `{}`: {named} refused. What was written waits \
         on this machine and is sent once the person has signed in again with `loft remote \
         login`. Tell the person.",
        remote.companion("yard")
    )
}

/// The notice for the one sign-in to `remote`.
fn of_one(remote: &Remote) -> String {
    notice(
        remote,
        &format!("the sign-in to `{}` was", remote.address()),
    )
}

#[test]
fn a_prompt_after_a_refused_sign_in_tells_the_agent_what_waits_and_what_signs_in_again() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let asked = remote.requests().len();
    assert_eq!(prompted(&yard, "s7"), Some(of_one(&remote)));
    assert_eq!(remote.requests().len(), asked, "a prompt asks nobody");
}

#[test]
fn a_notice_names_the_remote_of_each_refused_sign_in_over_the_yard_server() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let [first, second] = ["a", "b"].map(|key| document_address(remote.origin(), key));
    let both = json!({ &first: lapsed(&remote), &second: lapsed(&remote) });
    keep(&yard.scratch, &both);
    waiting(&yard, &remote, 1);
    flush(&yard, &[]);
    let named = format!("the sign-ins to `{first}` and `{second}` were");
    assert_eq!(prompted(&yard, "s7"), Some(notice(&remote, &named)));
}

#[test]
fn two_yard_servers_that_wait_are_each_told_of_with_an_empty_line_between() {
    let remotes = [before(Behavior::Accepting), before(Behavior::Accepting)];
    let yard = Yard::new();
    let sign_ins: serde_json::Map<String, Value> = remotes
        .iter()
        .map(|remote| (remote.address(), lapsed(remote)))
        .collect();
    keep(&yard.scratch, &Value::from(sign_ins));
    for remote in &remotes {
        waiting(&yard, remote, 1);
    }
    flush(&yard, &[]);
    let mut notices = remotes.each_ref().map(of_one);
    notices.sort();
    assert_eq!(prompted(&yard, "s7"), Some(notices.join("\n\n")));
}

#[test]
fn a_session_is_told_of_a_refused_sign_in_once_and_of_the_next_one_refused_again() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let told = Some(of_one(&remote));
    assert_eq!(prompted(&yard, "s7"), told);
    assert_eq!(prompted(&yard, "s7"), None);
    assert_eq!(prompted(&yard, "s8"), told, "another session");
    covered(&yard, &[&remote], 0);
    lapse(&yard, &remote);
    unpaused(&yard, &remote);
    flush(&yard, &[]);
    assert_eq!(prompted(&yard, "s7"), told, "a new sign-in, refused too");
    assert_eq!(prompted(&yard, "s7"), None);
}

#[test]
fn the_prompt_that_asks_for_yard_brings_the_briefing_alone_and_the_next_one_the_notice() {
    let remote = before(Behavior::Accepting);
    let yard = on_request(refused_once(&remote));
    assert_eq!(prompted(&yard, "s7"), None, "Yard Client waits");
    let asked = hook(&yard, &submits(&yard, "s7", "/loft:yard"), None);
    let briefing = context(&asked).unwrap();
    assert!(briefing.contains("`yard_read`"), "{briefing}");
    assert!(!briefing.contains("no longer reaches"), "{briefing}");
    assert_eq!(prompted(&yard, "s7"), Some(of_one(&remote)));
}

#[test]
fn once_the_refused_sign_in_was_replaced_or_removed_a_prompt_brings_no_notice() {
    for replaced in [true, false] {
        let remote = before(Behavior::Accepting);
        let yard = refused_once(&remote);
        let endpoint = remote.companion("yard");
        let record = flush_record(&yard, &endpoint);
        let now_kept: &[&Remote] = if replaced { &[&remote] } else { &[] };
        covered(&yard, now_kept, 3600);
        assert_eq!(prompted(&yard, "s7"), None, "replaced: {replaced}");
        assert_eq!(flush_record(&yard, &endpoint), record);
        assert_eq!(record["refusedClients"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn once_one_of_two_refused_sign_ins_was_replaced_or_removed_a_prompt_brings_no_notice() {
    for replaced in [true, false] {
        let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
        let [first, second] = ["a", "b"].map(|key| document_address(remote.origin(), key));
        let mut both = json!({ &first: lapsed(&remote), &second: lapsed(&remote) });
        keep(&yard.scratch, &both);
        waiting(&yard, &remote, 1);
        flush(&yard, &[]);
        if replaced {
            both[&second] = lapsed(&remote);
        } else {
            both.as_object_mut().unwrap().remove(&second);
        }
        keep(&yard.scratch, &both);
        assert_eq!(prompted(&yard, "s7"), None, "replaced: {replaced}");
        let record = flush_record(&yard, &remote.companion("yard"));
        assert_eq!(record["refusedClients"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn a_prompt_after_a_failure_that_passes_by_itself_brings_no_notice() {
    let unanswered = (under(RemoteScenario::failing(KEY, 503, None)), 0);
    let down = (before(Behavior::Failing(503)), 3600);
    for (remote, seconds) in [unanswered, down] {
        let yard = Yard::new();
        covered(&yard, &[&remote], seconds);
        waiting(&yard, &remote, 1);
        assert_eq!(flush(&yard, &[]).1["outcome"], "failed");
        assert_eq!(prompted(&yard, "s7"), None, "{seconds}");
    }
}

#[test]
fn a_subagent_s_hook_brings_no_notice_and_leaves_it_to_the_main_agent_s_prompt() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let mut subagent = submits(&yard, "s7", "Go on");
    subagent["agent_id"] = json!("child");
    subagent["agent_type"] = json!("reviewer");
    assert_eq!(hook(&yard, &subagent, None)["hookOutput"], json!({}));
    assert_eq!(prompted(&yard, "s7"), Some(of_one(&remote)));
}

#[test]
fn a_prompt_in_a_tree_that_does_not_use_loft_brings_no_notice() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let elsewhere = Scratch::empty();
    let mut outside = submits(&yard, "s7", "Go on");
    outside["cwd"] = json!(elsewhere.0.canonicalize().unwrap());
    assert_eq!(hook(&yard, &outside, None)["hookOutput"], json!({}));
    assert!(!yard.scratch.home().join(".yard/claude").exists());
    assert_eq!(prompted(&yard, "s7"), Some(of_one(&remote)));
}

#[test]
fn where_the_session_s_activity_cannot_be_kept_no_prompt_brings_the_notice() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    // A directory stands where the session's activity would be written.
    let activity = yard.scratch.home().join(".yard/claude/activity/s7.json");
    fs::create_dir_all(activity).unwrap();
    assert_eq!(prompted(&yard, "s7"), None);
    assert_eq!(prompted(&yard, "s8"), Some(of_one(&remote)));
}
