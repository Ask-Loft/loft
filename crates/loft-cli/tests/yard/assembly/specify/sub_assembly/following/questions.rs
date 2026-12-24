//! A base-move question through the commands: written with no options, it holds those `loft`
//! gives it, to go on, to rebase where the branch lacks the commit, and to go back to each station
//! before the Assembly's, no further than Build for a sub-assembly; options the agent writes, and
//! a commit the base does not hold, are refused, changing no file; and a read, the agent's and the
//! page's, gives with it what its move touched when it was sent.

use serde_json::json;

use super::super::main_planned;
use super::super::shipping::{AGENT, read_in, sub_at_ship, written};
use super::{ABSENT, ABSENT_NAME, TIP, asking, at_qa, labels, moved_by, refused, says, touching};
use crate::common::served::{Served, log_of};
use crate::common::yard::block;

/// The options of the base-move question `moved` sent at QA by the Assembly of [`at_qa`], whose
/// branch holds [`TIP`] where `held` says.
fn options_at_qa(held: bool) -> Vec<String> {
    let mut yard = at_qa();
    yard.git = touching(yard.git.clone(), held);
    let sent = yard.write("s1", &asking("moved", "qa", TIP).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    labels(&yard.read("s1", &[]), "moved")
}

#[test]
fn a_question_on_a_move_the_branch_lacks_holds_going_on_rebasing_and_going_back_after_a_rebase() {
    assert_eq!(
        options_at_qa(false),
        [
            "Go on",
            "Rebase",
            "Rebase and go back to Build",
            "Rebase and go back to Specify",
            "Rebase and go back to Intent",
        ]
    );
}

#[test]
fn a_question_on_a_move_the_branch_holds_holds_going_on_and_going_back() {
    assert_eq!(
        options_at_qa(true),
        [
            "Go on",
            "Go back to Build",
            "Go back to Specify",
            "Go back to Intent",
        ]
    );
}

#[test]
fn options_the_agent_writes_for_a_base_move_question_are_refused() {
    let mut yard = at_qa();
    yard.git = touching(yard.git.clone(), false);
    let mut batch = asking("moved", "qa", TIP);
    batch[0]["options"] = json!([{"label": "Go on"}, {"label": "Rebase"}]);
    let args = ["write", "--session", "s1", "--send"];
    let messages = refused(&yard, ("write", &args), Some(&batch.to_string()));
    assert!(
        says(&messages, &["`options`", "which `loft` gives"]),
        "{messages:?}"
    );
}

#[test]
fn a_sub_assembly_is_offered_no_station_before_build() {
    let yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    for (held, expected) in [
        (
            false,
            vec![
                "Go on",
                "Rebase",
                "Rebase and go back to QA",
                "Rebase and go back to Build",
            ],
        ),
        (true, vec!["Go on", "Go back to QA", "Go back to Build"]),
    ] {
        let git = moved_by(git.clone(), &["src/shelf.rs"], |_| {}, held);
        let id = if held { "held" } else { "lacked" };
        written(&yard, &git, (&sub, AGENT), &asking(id, "ship", TIP), &[]);
        let read = read_in(&yard, &git, (&sub, AGENT));
        assert_eq!(labels(&read, id), expected, "{read}");
    }
}

#[test]
fn a_question_naming_a_commit_the_base_does_not_hold_is_refused_naming_it() {
    let mut yard = at_qa();
    yard.git = touching(yard.git.clone(), false);
    let unknown = "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f";
    let batch = asking("moved", "qa", unknown).to_string();
    let args = ["write", "--session", "s1", "--send"];
    let messages = refused(&yard, ("write", &args), Some(&batch));
    assert!(says(&messages, &["`baseMove`", unknown]), "{messages:?}");
}

#[test]
fn a_read_gives_with_a_base_move_question_what_its_move_touched_when_it_was_sent() {
    let mut yard = at_qa();
    let before = yard.git.clone();
    yard.git = touching(before.clone(), false);
    let sent = yard.write("s1", &asking("moved", "qa", TIP).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let touched = json!({
        "commit": TIP,
        "held": false,
        "files": ["src/shelf.rs"],
        "nodes": [{"key": ABSENT, "kind": "criterion", "name": ABSENT_NAME}],
    });
    // The base no longer moves as it did, and the question keeps what its move touched then.
    yard.git = moved_by(before, &["src/lend.rs"], |_| {}, false);
    let read = yard.read("s1", &[]);
    let body = &block(&read, "moved")["version"]["body"];
    assert_eq!(body["baseMove"], touched, "{body}");
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let page = log_of(&yard, &served, read["branch"].as_str().unwrap());
    assert_eq!(
        block(&page, "moved")["version"]["body"]["baseMove"],
        touched
    );
}
