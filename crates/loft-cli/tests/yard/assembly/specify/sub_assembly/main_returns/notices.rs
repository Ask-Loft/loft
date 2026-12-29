//! The notices a main's return and its revised spec diff approved keep for the other side of the
//! split, in the Yard home: one for the last session of each sub-assembly the return pauses, and
//! of each the approval resumes, and one for the main's last session where a sub-assembly's agent
//! sent the main back. A session counts as the last of an Assembly only while its main agent's
//! working stage lies in the Assembly's Yard Log, a session that continues another counts as it,
//! and the session whose command recorded what a notice tells is kept none.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::shipping::{AGENT, in_tree, main_git, merged_in, read_in, sub_at_ship, written};
use super::super::{MAIN, SUB, main_planned, start, sub_git, viewed};
use super::{REASON, SHARE, SHARER, approved_again, sent_back, split, started};
use crate::common::Scratch;
use crate::common::yard::Yard;
use crate::common::yard::claude::{context, hook, input};

/// The main Assembly's name: its branch's, since it was started with none.
const NAME: &str = MAIN;

/// The notices the Yard home keeps, by session; none where it keeps no file of them.
fn notices(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/notices.json");
    fs::read_to_string(path).map_or(Value::Null, |text| serde_json::from_str(&text).unwrap())
}

/// The texts of the notices kept for `session`, the oldest first.
fn texts(yard: &Yard, session: &str) -> Vec<String> {
    let kept = notices(yard);
    (kept[session].as_array().into_iter().flatten())
        .map(|notice| notice["text"].as_str().unwrap().to_owned())
        .collect()
}

/// Whether a file named for notices lies anywhere under `dir`.
fn holds_notices(dir: &Path) -> bool {
    fs::read_dir(dir).unwrap().flatten().any(|entry| {
        let path = entry.path();
        let named = entry.file_name().to_string_lossy().contains("notice");
        named || (path.is_dir() && holds_notices(&path))
    })
}

/// Asserts that `text` holds each of `words`.
fn says(text: &str, words: &[&str]) {
    for words in words {
        assert!(text.contains(words), "{words}: {text}");
    }
}

/// The main sent back to Specify for [`REASON`] in the chat by the agent of `session`, recorded in
/// the main's worktree: the return's result.
fn sent_back_by(yard: &Yard, git: &GitScenario, session: &str) -> Value {
    let args = ["assembly", "back", "--to", "specify", "--reason", REASON];
    let by = (&yard.scratch, session);
    let (code, sent) = in_tree(yard, git, by, ("assembly-back", &args));
    assert_eq!(code, Some(0), "{sent}");
    sent
}

/// Keep a shelf started from `yard`'s main by the main's own agent, `s1`, in a worktree cut from
/// the base `develop`, with git as that worktree sees it.
fn started_by_main(yard: &Yard) -> (Scratch, GitScenario) {
    let (based, shelf) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    let git = sub_git(yard, &shelf, &based);
    let (code, started) = start(yard, &git, (&shelf, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    (shelf, git)
}

#[test]
fn a_main_sent_back_keeps_a_notice_in_the_yard_home_for_each_paused_sub_assembly_s_last_session() {
    let (yard, shelf, share, git) = split();
    sent_back(&yard, &git);
    let kept = notices(&yard);
    let sessions: Vec<&String> = kept.as_object().unwrap().keys().collect();
    assert_eq!(sessions, [AGENT, SHARER], "{kept}");
    let sides = [
        (&shelf, AGENT, "Keep a shelf", SUB),
        (&share, SHARER, "Share it", SHARE),
    ];
    for ((tree, git), session, name, branch) in sides {
        let notice = &kept[session][0];
        let key = &read_in(&yard, git, (tree, session))["yardLog"]["key"];
        let named = json!({"name": name, "key": key, "branch": branch});
        assert_eq!(notice["assembly"], named, "{notice}");
        let text = notice["text"].as_str().unwrap();
        let returned = format!(
            "Its main Assembly \"{NAME}\", on `{MAIN}`, was sent back to Specify, for the \
             person's reason: \"{REASON}\"."
        );
        let paused = "It is paused until the main's spec diff is approved again: do nothing on it \
                      while it is paused.";
        says(text, &[&returned, paused]);
    }
    for tree in [&yard.scratch, &shelf.0, &share.0] {
        assert!(
            !holds_notices(&tree.0),
            "a notice lies in {}",
            tree.0.display()
        );
    }
}

#[test]
fn a_sub_assembly_s_agent_sending_the_main_back_keeps_a_notice_for_the_main_s_last_session() {
    let (yard, _shelf, _share, git) = split();
    sent_back_by(&yard, &git, AGENT);
    // The shelf's agent wrote the main's Yard Log last, but its working stage lies in the shelf's.
    let main = &notices(&yard)["s1"][0];
    assert_eq!(main["assembly"]["branch"], MAIN, "{main}");
    let text = main["text"].as_str().unwrap();
    let returned = [
        "It was sent back to Specify by the agent of its sub-assembly 1 (\"Keep a shelf\")",
        REASON,
        "Its sub-assemblies at work are paused until its spec diff is approved again.",
    ];
    says(text, &returned);
    assert_eq!(texts(&yard, AGENT), Vec::<String>::new());
    let shared = texts(&yard, SHARER);
    assert_eq!(shared.len(), 1, "{shared:?}");
    says(
        &shared[0],
        &["It is paused until the main's spec diff is approved again"],
    );
}

#[test]
fn a_return_the_main_s_own_last_session_records_keeps_no_notice_for_it() {
    let (yard, _shelf, _share, git) = split();
    sent_back(&yard, &git);
    assert_eq!(notices(&yard).get("s1"), None);
}

#[test]
fn the_main_s_revised_spec_diff_approved_tells_each_sub_assembly_it_resumed_how_and_by_whom() {
    let (yard, _shelf, _share, git) = split();
    sent_back(&yard, &git);
    approved_again(&yard, &git);
    let shelf = texts(&yard, AGENT);
    assert_eq!(shelf.len(), 2, "{shelf:?}");
    let approved = format!(
        "Ada Reader approved the spec diff of its main Assembly \"{NAME}\", on `{MAIN}`, again, \
         by its approval `spec-2`."
    );
    let went_back = [
        approved.as_str(),
        "It went back to Specify, since its part changed: the criterion \
         `00000000-0000-4000-8000-000000000029`",
        "Write its new part onto its tree with `loft yard assembly part`.",
    ];
    says(&shelf[1], &went_back);
    let share = texts(&yard, SHARER);
    assert_eq!(share.len(), 2, "{share:?}");
    assert_eq!(share[1], format!("{approved} It resumes at its station."));
}

#[test]
fn a_shipped_or_dropped_sub_assembly_gets_no_notice_of_the_main_s_return_or_its_approval() {
    let yard = main_planned();
    let (shelf, shelf_git) = sub_at_ship(&yard);
    let (code, shipped) = merged_in(&yard, &shelf_git, (&shelf, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    let (share, share_git) = started(&yard, (SHARE, "share", SHARER));
    let drop = ["close", "--drop", "Sharing waits."];
    let (code, dropped) = in_tree(&yard, &share_git, (&share, SHARER), ("close", &drop));
    assert_eq!(code, Some(0), "{dropped}");
    let git = main_git(&yard, &[(&shelf, SUB), (&share, SHARE)]);
    sent_back(&yard, &git);
    approved_again(&yard, &git);
    assert_eq!(texts(&yard, AGENT), Vec::<String>::new());
    assert_eq!(texts(&yard, SHARER), Vec::<String>::new());
}

#[test]
fn a_sub_assembly_s_own_session_is_its_last_once_its_working_stage_lies_there_though_the_main_s_agent_started_it()
 {
    let yard = main_planned();
    let (shelf, shelf_git) = started_by_main(&yard);
    let git = main_git(&yard, &[(&shelf, SUB)]);
    // The main's agent made the shelf's stage of Specify active; the shelf's own agent takes it
    // up and records its view there.
    let taken = json!({"id": "specify", "kind": "stage", "title": "specify", "status": "active"});
    let view = viewed("view")[0].clone();
    written(
        &yard,
        &shelf_git,
        (&shelf, AGENT),
        &json!([taken, view]),
        &[],
    );
    sent_back(&yard, &git);
    let told = texts(&yard, AGENT);
    assert_eq!(told.len(), 1, "{}", notices(&yard));
    says(
        &told[0],
        &["It is paused until the main's spec diff is approved again"],
    );
}

#[test]
fn an_assembly_in_which_no_session_s_main_agent_had_its_working_stage_keeps_no_notice() {
    let yard = main_planned();
    let (shelf, _) = started_by_main(&yard);
    let sent = sent_back_by(&yard, &main_git(&yard, &[(&shelf, SUB)]), "s4");
    assert_eq!(sent["subAssemblies"][0]["outcome"], "paused", "{sent}");
    assert_eq!(notices(&yard), Value::Null);
}

#[test]
fn a_notice_for_a_session_continued_since_is_kept_for_its_chain_and_given_to_the_session_that_continues_it()
 {
    let (yard, _shelf, _share, git) = split();
    let continued = yard.run(&["continue", "--session", "s9", "--from", "s1"]);
    assert!(continued.status.success(), "{continued:?}");
    let note = json!([{"id": "carried", "kind": "note", "stage": "build",
                       "markdown": "Carried on."}]);
    written(&yard, &git, (&yard.scratch, "s9"), &note, &[]);
    sent_back_by(&yard, &git, AGENT);
    assert_eq!(notices(&yard)["s1"].as_array().map(Vec::len), Some(1));
    // Kept until a hook of the session gives it.
    assert_eq!(notices(&yard).get("s9"), None);
    let mut ended = input(&yard, "PostToolUse", "s9");
    ended["tool_name"] = json!("Read");
    let answered = hook(&yard, &ended, None);
    let given = context(&answered).unwrap_or_default();
    says(
        given,
        &["by the agent of its sub-assembly 1", "on `feature`"],
    );
    assert_eq!(notices(&yard).get("s1"), None);
}
