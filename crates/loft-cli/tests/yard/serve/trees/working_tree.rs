//! The page server files each event under its agent's working tree: the worktree its session
//! wrote in whose Yard Log holds the agent's working stage, else the directory the event names.
//! Where that tree has no open Yard Log, the event is filed where its agent's last event was, else
//! its main agent's, while that Yard Log is open.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use crate::common::Scratch;
use crate::common::yard::events::{event, open, post, posted_log, session_file, tokens};
use crate::common::yard::{BRANCH, Yard};

const THERE: &str = r#"[{"id": "there", "kind": "stage", "title": "There", "status": "active"}]"#;
const THERE_DONE: &str =
    r#"[{"id": "there", "kind": "stage", "title": "There", "status": "done"}]"#;

/// The top of `scratch` as events and the event log name it.
fn top(scratch: &Scratch) -> String {
    scratch.0.canonicalize().unwrap().display().to_string()
}

/// Opens the stage `there` in the worktree `there` for session `s1`'s main agent.
fn work_there(yard: &Yard, there: &Scratch, batch: &str) {
    let tree = there.0.display().to_string();
    let written = yard.write("s1", batch, &["--tree", &tree]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// The live copy of session `s1`'s tokens file for the Yard Log of the worktree `there`, in its
/// git directory, as text.
fn tokens_there(there: &Scratch) -> Option<String> {
    fs::read_to_string(crate::common::yard::live_at(&there.0, BRANCH).join("tokens/s1.yaml")).ok()
}

fn request(yard: &Yard, second: u32, input: u64) -> Value {
    let more = json!({ "model": "opus", "tokens": tokens(input, 0, 0, 1) });
    event(yard, "request", second, &more)
}

#[test]
fn a_main_agent_s_event_is_filed_under_the_worktree_that_holds_its_working_stage() {
    let (yard, served) = open();
    let there = Scratch::empty();
    work_there(&yard, &there, THERE);
    post(&served, &[request(&yard, 1, 7)]);
    let kept = posted_log(&yard, "s1");
    assert_eq!(kept[0]["tree"], top(&there).as_str(), "{kept:?}");
    let text = tokens_there(&there).unwrap();
    assert!(text.contains("tokens:\n  input: 7\n"), "{text}");
    assert!(session_file(&yard, "tokens", "s1").is_none());
}

#[test]
fn the_events_of_a_turn_whose_working_stage_moves_are_split_where_it_moved() {
    let (yard, served) = open();
    let there = Scratch::empty();
    work_there(&yard, &there, THERE);
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            request(&yard, 1, 3),
        ],
    );
    work_there(&yard, &there, THERE_DONE);
    post(&served, &[request(&yard, 2, 5)]);
    let trees: Vec<Value> = posted_log(&yard, "s1")
        .iter()
        .map(|line| line["tree"].clone())
        .collect();
    let (theirs, ours) = (top(&there), top(&yard.scratch));
    assert_eq!(trees, [json!(theirs), json!(theirs), json!(ours)]);
    assert!(tokens_there(&there).unwrap().contains("  input: 3\n"));
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("tokens:\n  input: 5\n"), "{text}");
}

#[test]
fn a_worktree_whose_yard_log_is_closed_never_takes_an_event() {
    let (yard, served) = open();
    let there = Scratch::empty();
    work_there(&yard, &there, THERE);
    let tree = there.0.display().to_string();
    yard.run(&["close", "--session", "s1", "--tree", &tree]);
    post(&served, &[request(&yard, 1, 2)]);
    assert_eq!(
        posted_log(&yard, "s1")[0]["tree"],
        top(&yard.scratch).as_str()
    );
}

#[test]
fn a_subagent_in_a_worktree_of_its_own_files_its_events_there_while_its_main_agent_works_elsewhere()
{
    let (yard, served) = open();
    let (there, own) = (Scratch::empty(), Scratch::empty());
    let planned = r#"[{"id": "later", "kind": "stage", "title": "Later", "status": "planned"}]"#;
    work_there(&yard, &own, planned);
    work_there(&yard, &there, THERE);
    let mut sub = request(&yard, 1, 4);
    sub["dir"] = json!(top(&own));
    sub["agent"] = json!({ "id": "a1", "type": "Explore" });
    let main = event(&yard, "turn.start", 0, &json!({}));
    post(&served, &[main, sub]);
    let kept = posted_log(&yard, "s1");
    assert_eq!(kept[0]["tree"], top(&there).as_str(), "{kept:?}");
    assert_eq!(kept[1]["tree"], top(&own).as_str(), "{kept:?}");
}

/// Switches `yard`'s worktree onto the branch `other`, which holds no Yard Log, as `git switch`
/// does under the page server.
fn switch(yard: &Yard, other: &str) {
    let git = GitScenario::clean_on(other)
        .with_config("user.name", "Ada Reader")
        .with_config("user.email", "ada@example.com");
    // The running page server's git reads the scenario installed where its own was.
    let _ = git.install(&yard.scratch.plant());
}

#[test]
fn an_event_made_on_a_branch_with_no_yard_log_is_kept_where_its_agent_s_last_event_was() {
    let (yard, served) = open();
    post(&served, &[request(&yard, 1, 3)]);
    switch(&yard, "rebase");
    let posted = post(&served, &[request(&yard, 2, 5)]);
    assert_eq!(posted["recorded"], 1, "{posted}");
    let kept = posted_log(&yard, "s1");
    assert_eq!(kept[1]["tree"], top(&yard.scratch).as_str(), "{kept:?}");
    assert_eq!(kept[1]["branch"], BRANCH, "{kept:?}");
    assert_eq!(kept[1]["stage"], kept[0]["stage"], "{kept:?}");
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("tokens:\n  input: 8\n"), "{text}");
}

#[test]
fn a_subagent_in_a_worktree_with_no_yard_log_is_kept_where_its_main_agent_s_last_event_was() {
    let (yard, served) = open();
    let own = Scratch::empty();
    post(&served, &[event(&yard, "turn.start", 0, &json!({}))]);
    let mut sub = request(&yard, 1, 4);
    sub["dir"] = json!(top(&own));
    sub["agent"] = json!({ "id": "a1", "type": "Explore" });
    post(&served, &[sub]);
    let kept = posted_log(&yard, "s1");
    assert_eq!(kept[1]["tree"], top(&yard.scratch).as_str(), "{kept:?}");
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(
        text.contains("  - agent: a1\n    type: Explore\n"),
        "{text}"
    );
}

#[test]
fn an_event_is_never_kept_in_the_closed_yard_log_that_kept_its_agent_s_last_event() {
    let (yard, served) = open();
    post(&served, &[request(&yard, 1, 3)]);
    yard.run(&["close", "--session", "s1"]);
    switch(&yard, "rebase");
    let posted = post(&served, &[request(&yard, 2, 5)]);
    assert_eq!(posted["skipped"], 1, "{posted}");
    assert_eq!(posted_log(&yard, "s1").len(), 1);
}

#[test]
fn a_main_agent_s_event_records_its_directory_for_its_subagents() {
    let (yard, served) = open();
    let elsewhere = Scratch::empty();
    let mut main = event(&yard, "turn.start", 0, &json!({}));
    main["dir"] = json!(top(&elsewhere));
    post(&served, &[main]);
    assert_eq!(
        yard.home_file("session-dirs.json"),
        json!({ "s1": top(&elsewhere) })
    );
}
