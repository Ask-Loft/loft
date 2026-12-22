//! The guards that hold a rebase, a merge or a pull of an Assembly's base, through the Claude Yard
//! hook and Codex's native hook, with git as the simulator scripts it: at Build one is denied while
//! a task is active, naming the task, and goes through with none, as at Order; at Specify, QA and
//! Ship one is denied, saying to ask the person with a base-move question, until they answer one
//! with a rebase for what it brings or a later commit. A git command that brings no base goes
//! through. While a rebase or a merge is stopped, an edit of a file under `spec/` that git holds as
//! unmerged goes through, an edit of one it does not is denied as before outside Specify, and
//! continuing goes through.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{
    ABSENT_PATH, FETCHED, MOVED, OWN, TIP, answered_with, asking, at_qa, touching, tracking,
};
use crate::common::served::Served;
use crate::common::yard::claude::{PRODUCT, denied, guards, hook, input, running};
use crate::common::yard::events::{dir, post};
use crate::common::yard::{EPOCH_TEXT, Yard};
use crate::yard::assembly::{planned, started_with, work};
use crate::yard::codex;

/// The base as git last fetched it, as an agent names it.
const BASE: &str = "origin/develop";

/// A rebase, a merge and a pull that each bring the base into the branch.
const BRINGING: [&str; 3] = [
    "git rebase origin/develop",
    "git fetch origin && git merge --no-ff develop",
    "git pull --rebase origin develop",
];

/// The index entry of an unmerged path.
const BLOB: &str = "e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1";

fn served(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

/// The reason the Claude Yard hook denies session `s1`'s main agent `command` with, where it does.
fn denial(yard: &Yard, command: &str) -> Option<String> {
    denied(&hook(yard, &running(yard, command), None)).map(str::to_owned)
}

/// The reason the Claude Yard hook denies session `s1`'s main agent an edit of `path` with, from
/// the tree's top, where it does.
fn edit_denial(yard: &Yard, path: &str) -> Option<String> {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!("Edit");
    start["tool_input"] = json!({"file_path": yard.scratch.0.join(path).display().to_string()});
    denied(&hook(yard, &start, None)).map(str::to_owned)
}

/// An Assembly at Build whose plan the person approved, in a repository whose local `develop`
/// tracks `origin/develop`.
fn at_build() -> Yard {
    let mut yard = planned(Yard::with_spec());
    yard.git = tracking(yard.git.clone());
    yard
}

/// Makes the task [`work`] of `yard` active.
fn working(yard: &Yard) {
    let written = yard.write("s1", &json!([work("active")]).to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// Whether `reason` holds each of `words`.
fn says(reason: &str, words: &[&str]) -> bool {
    words.iter().all(|word| reason.contains(word))
}

#[test]
fn a_rebase_merge_or_pull_of_the_base_mid_task_is_denied_naming_the_task_and_goes_through_with_none()
 {
    let yard = at_build();
    let _served = served(&yard);
    for command in BRINGING {
        assert_eq!(denial(&yard, command), None, "{command}");
    }
    working(&yard);
    for command in BRINGING {
        let reason = denial(&yard, command).unwrap_or_else(|| panic!("not denied: {command}"));
        let named = [
            "`follow-base-mid-task`",
            "the task `work` (\"Build it\") is active",
            "Next: 1. Finish the task `work`",
        ];
        assert!(says(&reason, &named), "{reason}");
    }
    let refused = ("follow-base-mid-task".to_owned(), "refused".to_owned());
    assert_eq!(guards(&yard), vec![refused; 3]);
}

#[test]
fn a_git_command_that_brings_no_base_into_the_branch_goes_through_mid_task() {
    let mut yard = at_build();
    let _served = served(&yard);
    working(&yard);
    for command in [
        "git status && git log --oneline origin/develop",
        "git fetch origin develop",
        "git rebase main",
        "git merge feature/lend",
        "git pull",
        "git rebase --continue",
        "git merge --abort",
    ] {
        assert_eq!(denial(&yard, command), None, "{command}");
    }
    // A base the branch holds already brings nothing into it, but for a pull, which fetches first.
    yard.git = (yard.git.clone().ancestry(BASE, "HEAD", true)).ancestry("develop", "HEAD", true);
    assert_eq!(denial(&yard, "git rebase origin/develop"), None);
    assert_eq!(denial(&yard, "git merge develop"), None);
    assert_eq!(guards(&yard), Vec::new());
    let pulled = denial(&yard, "git pull --rebase origin develop");
    assert!(pulled.is_some(), "a pull fetches first");
}

#[test]
fn a_rebase_onto_the_base_at_order_goes_through_while_a_task_is_active() {
    let mut yard = started_with(Yard::with_spec());
    yard.git = tracking(yard.git.clone());
    let task = json!([{"id": "look", "kind": "task", "stage": "order", "title": "Look around",
                       "state": "active"}]);
    let written = yard.write("s1", &task.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    for command in BRINGING {
        assert_eq!(denial(&yard, command), None, "{command}");
    }
}

/// Asks the person with the base-move question `id` at QA on `commit`, which they answer `label`.
fn asked(yard: &Yard, id: &str, commit: &str, label: &str) {
    let sent = yard.write("s1", &asking(id, "qa", commit).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    answered_with(yard, id, label);
}

#[test]
fn a_rebase_of_the_base_at_qa_is_denied_saying_to_ask_until_the_person_chooses_one_for_its_move() {
    let mut yard = at_qa();
    // The base moved to TIP, after MOVED; the guards refuse it whatever level they act at.
    yard.git = touching(yard.git.clone(), false)
        .with_config("loft.guards", "record")
        .ancestry(MOVED, FETCHED, true)
        .ancestry(BASE, MOVED, false)
        .ancestry(BASE, TIP, true)
        .ancestry("develop", TIP, true);
    let _served = served(&yard);
    let rebase = "git rebase origin/develop";
    let reason = denial(&yard, rebase).expect("the rebase is denied");
    let asking_words = [
        "`follow-base-unasked`",
        "at `qa`",
        "base-move question",
        "`Rebase`",
    ];
    assert!(says(&reason, &asking_words), "{reason}");
    // Going on, or a rebase chosen for a commit before the one it brings, lets nothing through.
    for (id, commit, label) in [("on", TIP, "Go on"), ("early", MOVED, "Rebase")] {
        asked(&yard, id, commit, label);
        assert!(denial(&yard, rebase).is_some(), "{label} for {commit}");
    }
    asked(&yard, "chosen", TIP, "Rebase");
    assert_eq!(denial(&yard, rebase), None);
    // A pull fetches first, so no answer can be seen to choose what it brings.
    let pulled = denial(&yard, "git pull origin develop").expect("the pull is denied");
    assert!(
        says(&pulled, &["`git pull`", "rather than pull"]),
        "{pulled}"
    );
}

/// The files of a stopped rebase or merge: [`PRODUCT`] unmerged.
fn conflicted(git: GitScenario) -> GitScenario {
    git.with("UU", PRODUCT).unmerged("100644", BLOB, 2, PRODUCT)
}

#[test]
fn while_a_rebase_of_the_base_is_stopped_an_unmerged_spec_file_is_edited_staged_and_the_rebase_continued()
 {
    let mut yard = at_build();
    yard.git = conflicted(yard.git.clone().rebasing(OWN, "refs/heads/feat/shelf"));
    let _served = served(&yard);
    assert_eq!(edit_denial(&yard, PRODUCT), None);
    let merged = edit_denial(&yard, ABSENT_PATH).expect("a file git holds as merged is denied");
    assert!(
        says(&merged, &["`spec-outside-specify`", "at `build`"]),
        "{merged}"
    );
    for command in [
        "git add spec/ && git rebase --continue",
        "git -c core.editor=true rebase --continue",
    ] {
        assert_eq!(denial(&yard, command), None, "{command}");
    }
}

/// The event the Claude mod posts as session `s1`'s main agent starts the edit `call` of a file
/// under `spec/`.
fn spec_edit_heard(yard: &Yard, served: &Served, call: &str) {
    let edit = json!({"session": "s1", "dir": dir(yard), "at": EPOCH_TEXT, "kind": "tool.start",
                      "tool": "Edit", "call": call, "spec": true});
    post(served, &[edit]);
}

#[test]
fn a_stopped_rebase_of_the_base_is_resolved_in_spec_then_in_code_staged_and_continued_with_no_breach()
 {
    let mut yard = at_build();
    let checked_out = yard.git.clone().committed("c0", &["src/shelf.rs"]);
    yard.git = conflicted(checked_out.clone().rebasing(OWN, "refs/heads/feat/shelf"))
        .with("UU", "src/shelf.rs")
        .unmerged("100644", BLOB, 2, "src/shelf.rs");
    let served = served(&yard);
    assert_eq!(edit_denial(&yard, PRODUCT), None);
    // The edit of the unmerged spec file leaves the agent free to resolve the code file.
    spec_edit_heard(&yard, &served, "e1");
    assert_eq!(edit_denial(&yard, "src/shelf.rs"), None);
    let ended = hook(&yard, &input(&yard, "Stop", "s1"), None);
    assert_ne!(ended["hookOutput"]["decision"], "block", "{ended}");
    let staged = "git add spec/ src/shelf.rs && git commit --no-edit && git rebase --continue";
    let mut start = running(&yard, staged);
    start["tool_use_id"] = json!("t1");
    assert_eq!(denied(&hook(&yard, &start, None)), None);
    // The call commits the resolution while the rebase is stopped, then finishes the rebase.
    yard.git = checked_out
        .moved("c1", "commit: Shelve books", &[PRODUCT])
        .moved("c2", "rebase (continue): Lend books", &["src/shelf.rs"])
        .moved(
            "c3",
            "rebase (finish): returning to refs/heads/feat/shelf",
            &[],
        );
    let mut finished = start;
    finished["hook_event_name"] = json!("PostToolUse");
    hook(&yard, &finished, None);
    assert_eq!(guards(&yard), Vec::new());
}

#[test]
fn a_commit_that_continues_a_stopped_rebase_of_the_base_is_not_refused_as_one_that_changes_spec() {
    let mut yard = at_build();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let _served = served(&yard);
    let commit = "git commit --no-edit";
    let reason = denial(&yard, commit).expect("with nothing stopped, the commit is denied");
    assert!(reason.contains("`spec-outside-specify`"), "{reason}");
    yard.git = yard.git.clone().rebasing(OWN, "refs/heads/feat/shelf");
    assert_eq!(denial(&yard, commit), None);
}

#[test]
fn while_a_merge_of_the_base_is_stopped_at_qa_an_unmerged_spec_file_is_edited_and_the_merge_continued()
 {
    let mut yard = at_qa();
    yard.git = conflicted(yard.git.clone().merging(TIP));
    let _served = served(&yard);
    assert_eq!(edit_denial(&yard, PRODUCT), None);
    let merged = edit_denial(&yard, ABSENT_PATH).expect("a file git holds as merged is denied");
    assert!(
        says(&merged, &["`spec-outside-specify`", "at `qa`"]),
        "{merged}"
    );
    for command in [
        "git add spec/ && git merge --continue",
        "git commit --no-edit",
    ] {
        assert_eq!(denial(&yard, command), None, "{command}");
    }
}

#[test]
fn a_codex_agent_s_rebase_of_the_base_mid_task_is_denied_through_its_native_hook_naming_the_task() {
    let yard = at_build();
    let _served = served(&yard);
    working(&yard);
    let mut start: Value = codex::event(&yard, "PreToolUse");
    start["tool_name"] = json!("Bash");
    start["tool_use_id"] = json!("c-1");
    start["tool_input"] = json!({"command": "git rebase origin/develop"});
    let output = codex::hook(&yard, &start);
    let reason = denied(&output).expect("the rebase is denied");
    let named = ["`follow-base-mid-task`", "the task `work` (\"Build it\")"];
    assert!(says(reason, &named), "{reason}");
}
