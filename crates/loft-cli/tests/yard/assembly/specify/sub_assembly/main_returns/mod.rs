//! A main Assembly's returns reaching its sub-assemblies through the commands, each sub-assembly run
//! by an agent of its own in a worktree beside the main's: the main sent back to Specify pauses
//! each sub-assembly at work, the return its cause, which the person cannot resume and which holds
//! its agent as the person's pause does; the main's
//! revised spec diff approved resumes each, at its station where its part is unchanged, as it goes
//! back to Specify where its part changed, even by a node's body alone, naming the nodes and the
//! main's approval with the person; its next view there is compared at the commit of the main's
//! branch that holds the revised state, once one does. A sub-assembly that shipped or was dropped
//! is left as it is, and one no worktree holds is named as not reached. Each side is told of the
//! other's doing by the notices kept for its last session.

mod notices;

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::shipping::{AGENT, in_tree, main_git, merged_in, read_in, sub_at_ship, written};
use super::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, ADDED, MAIN, PINNED, SHARE_A_LIST, SUB, at_once, committing_spec,
    holding, main_planned, path, run, share_it, sub_git_on, viewed,
};
use crate::common::Scratch;
use crate::common::base::COMMIT;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::denied;
use crate::common::yard::{Yard, document};

/// The branch of the sub-assembly Share it, and the session of its agent.
pub(super) const SHARE: &str = "feat/share-it";
pub(super) const SHARER: &str = "s3";

/// Why the person sends the main back.
const REASON: &str = "Keep a shelf keeps its books in order.";

/// A sub-assembly's worktree, with git as it sees it.
pub(super) type Worktree = (Scratch, GitScenario);

/// The person, as git names them.
pub(super) fn ada() -> Value {
    json!({"name": "Ada Reader", "email": "ada@example.com"})
}

/// A sub-assembly of `yard`'s main started by the agent of `session` from the main's task `task`,
/// on `branch`, in a worktree cut from the base `develop`, with git as that worktree sees it.
pub(super) fn started(yard: &Yard, (branch, task, session): (&str, &str, &str)) -> Worktree {
    let (based, sub) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    let git = sub_git_on(yard, (&sub, branch), &based);
    let parent = format!("{MAIN}:{task}");
    let args = ["assembly", "start", "--parent", &parent];
    let (code, started) = in_tree(yard, &git, (&sub, session), ("assembly-start", &args));
    assert_eq!(code, Some(0), "{started}");
    (sub, git)
}

/// [`started`], its view holding its part, which `part` brings onto its tree: at Build.
fn building(
    yard: &Yard,
    (branch, task, session): (&str, &str, &str),
    part: fn(&Scratch),
) -> Worktree {
    let (sub, git) = started(yard, (branch, task, session));
    part(&sub);
    written(yard, &git, (&sub, session), &viewed("view"), &[]);
    let read = read_in(yard, &git, (&sub, session));
    assert_eq!(read["yardLog"]["assembly"]["station"], "build", "{read}");
    (sub, git)
}

/// A main at Build with its sub-assemblies Keep a shelf, of [`AGENT`] on [`SUB`], and Share it, of
/// [`SHARER`] on [`SHARE`], each at Build: the main, each sub-assembly's worktree with git as it
/// sees it, and git as the main's worktree sees it beside both.
pub(super) fn split() -> (Yard, Worktree, Worktree, GitScenario) {
    let yard = main_planned();
    let shelf = building(&yard, (SUB, "shelf", AGENT), at_once);
    let share = building(&yard, (SHARE, "share", SHARER), share_it);
    let git = main_git(&yard, &[(&shelf.0, SUB), (&share.0, SHARE)]);
    (yard, shelf, share, git)
}

/// `loft yard <command>` by the main's agent `s1` in the main's worktree, with git answering from
/// `git`: its exit status and document.
pub(super) fn in_main(
    yard: &Yard,
    git: &GitScenario,
    (command, args): (&str, &[&str]),
) -> (Option<i32>, Value) {
    in_tree(yard, git, (&yard.scratch, "s1"), (command, args))
}

/// The main sent back to Specify for [`REASON`] in the chat: the return's result.
fn sent_back(yard: &Yard, git: &GitScenario) -> Value {
    let args = ["assembly", "back", "--to", "specify", "--reason", REASON];
    let (code, sent) = in_main(yard, git, ("assembly-back", &args));
    assert_eq!(code, Some(0), "{sent}");
    sent
}

/// The main's revised spec diff, which changes Keep a shelf's criterion [`ADDED`] again and leaves
/// Share it's part as it was, recorded in a view and an approval of their own and approved by the
/// person in the terminal: the answer's result.
fn approved_again(yard: &Yard, git: &GitScenario) -> Value {
    yard.scratch.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf at once.",
        "appears on the shelf at once, in order.",
    );
    approved_as_it_is(yard, (git, git))
}

/// The main's revised spec diff, as its tree now holds it, recorded in a view and an approval of
/// their own with git answering from `writing`, and approved by the person in the terminal with
/// git answering from `answering`: the answer's result.
fn approved_as_it_is(yard: &Yard, (writing, answering): (&GitScenario, &GitScenario)) -> Value {
    let answers = json!([{"to": 1, "metBy": [ADD_A_BOOK]}, {"to": 2, "metBy": [SHARE_A_LIST]}]);
    let batch = json!([
        {"id": "view-2", "kind": "loft", "stage": "specify", "view": "spec-change"},
        {"id": "spec-2", "kind": "approval", "stage": "specify", "title": "spec",
         "gate": "spec-approved", "answers": answers}
    ]);
    written(yard, writing, (&yard.scratch, "s1"), &batch, &["--send"]);
    let input = yard.scratch.home().join("answers.json");
    let approval = json!([{ "block": "spec-2", "verdict": "approved" }]);
    fs::write(&input, approval.to_string()).unwrap();
    let input = input.display().to_string();
    let args = ["answer", "--input", &input];
    let (code, answered) = in_main(yard, answering, ("answer", &args));
    assert_eq!(code, Some(0), "{answered}");
    answered
}

/// The Assembly section of the Yard Log in the worktree `tree`, as its agent `session` reads it.
pub(super) fn assembly_of(yard: &Yard, git: &GitScenario, by: (&Scratch, &str)) -> Value {
    read_in(yard, git, by)["yardLog"]["assembly"].clone()
}

#[test]
fn a_main_sent_back_to_specify_pauses_each_sub_assembly_at_work_naming_the_return_and_its_reason() {
    let (yard, shelf, share, git) = split();
    let sent = sent_back(&yard, &git);
    let main = yard.read("s1", &[])["yardLog"]["key"].clone();
    let reached = sent["subAssemblies"].as_array().unwrap();
    assert_eq!(reached.len(), 2, "{sent}");
    for ((reached, branch), (tree, git, session)) in reached
        .iter()
        .zip([SUB, SHARE])
        .zip([(&shelf.0, &shelf.1, AGENT), (&share.0, &share.1, SHARER)])
    {
        assert_eq!(reached["branch"], branch);
        assert_eq!(reached["outcome"], "paused", "{reached}");
        let assembly = assembly_of(&yard, git, (tree, session));
        assert_eq!(assembly["state"], "paused", "{assembly}");
        assert_eq!(assembly["station"], "build", "it stays at its station");
        let pause = &assembly["pauses"][0];
        assert_eq!(pause["key"], reached["pause"]);
        assert_eq!(pause["cause"], "main");
        assert_eq!(pause["main"], main);
        assert_eq!(pause["return"], sent["return"]["key"]);
        assert_eq!(pause["reason"], REASON);
        assert_eq!(pause["paused"]["act"]["by"], ada());
        assert_eq!(pause.get("resumed"), None, "{pause}");
    }
}

#[test]
fn the_person_s_resume_of_a_sub_assembly_its_main_s_return_paused_is_refused_saying_why() {
    let (yard, (shelf, shelf_git), _, git) = split();
    sent_back(&yard, &git);
    let before = snapshot(&shelf.0);
    let resume = ["assembly", "resume"];
    let (code, refused) = in_tree(
        &yard,
        &shelf_git,
        (&shelf, AGENT),
        ("assembly-resume", &resume),
    );
    assert_eq!(code, Some(1), "{refused}");
    let error = &refused["errors"][0];
    assert_eq!(error["kind"], "main");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("resumes by itself once the person approves the main's spec diff again"),
        "{message}"
    );
    assert!(snapshot(&shelf.0) == before, "a file changed");
}

/// The reason the Claude Code hook of the sub-assembly's agent denies its shell call of `command`
/// in the worktree `tree` with, git answering from `git`; none where it lets the call through.
fn denied_in(yard: &Yard, (tree, git): (&Scratch, &GitScenario), command: &str) -> Option<String> {
    let start = json!({"session_id": AGENT, "transcript_path": "/tmp/transcript.jsonl",
        "cwd": path(tree), "hook_event_name": "PreToolUse", "permission_mode": "default",
        "tool_name": "Bash", "tool_input": {"command": command}});
    let input = yard.scratch.home().join("hook.json");
    fs::write(&input, start.to_string()).unwrap();
    let input = input.display().to_string();
    let output = run(yard, git, &["claude", "hook", "--input", &input]);
    denied(&document("claude-hook", &output)).map(str::to_owned)
}

#[test]
fn a_sub_assembly_its_main_s_return_paused_holds_its_agent_as_the_person_s_pause_does() {
    let (yard, (shelf, shelf_git), _, git) = split();
    assert_eq!(denied_in(&yard, (&shelf, &shelf_git), "cargo test"), None);
    sent_back(&yard, &git);
    let reason = denied_in(&yard, (&shelf, &shelf_git), "cargo test").expect("denied");
    assert!(reason.contains("`assembly-paused`"), "{reason}");
    assert!(reason.contains("main Assembly back"), "{reason}");
    assert!(reason.contains(REASON), "{reason}");
    for command in ["git log --oneline", "git status --short && ls"] {
        let reason = denied_in(&yard, (&shelf, &shelf_git), command);
        assert_eq!(reason, None, "{command}");
    }
}

#[test]
fn the_main_s_revised_spec_diff_approved_resumes_each_sub_assembly_sending_back_one_whose_part_changed()
 {
    let (yard, shelf, share, git) = split();
    let sent = sent_back(&yard, &git);
    let paused: Vec<Value> = (sent["subAssemblies"].as_array().unwrap().iter())
        .map(|reached| reached["pause"].clone())
        .collect();
    // The main's branch has committed no `spec/` since its merge base.
    let answering = committing_spec(git.clone().base("refs/heads/develop", COMMIT), COMMIT, &[]);
    let answered = approved_again(&yard, &answering);
    let reached = answered["subAssemblies"].as_array().unwrap();
    assert_eq!(reached.len(), 2, "{answered}");

    // Keep a shelf, whose criterion the revised spec diff changed, goes back to Specify.
    let (sent_back, stays) = (&reached[0], &reached[1]);
    assert_eq!(sent_back["outcome"], "sent-back", "{sent_back}");
    assert_eq!(sent_back["resumed"], paused[0]);
    let changed = &sent_back["changed"];
    assert_eq!(changed.as_array().map(Vec::len), Some(1), "{changed}");
    assert_eq!(changed[0]["key"], ADDED);
    assert_eq!(changed[0]["change"], "changed");
    let assembly = assembly_of(&yard, &shelf.1, (&shelf.0, AGENT));
    assert_eq!(assembly["station"], "specify", "{assembly}");
    assert_ne!(assembly["state"], "paused");
    assert!(assembly["pauses"][0]["resumed"].is_object(), "{assembly}");
    let back = assembly["returns"].as_array().unwrap().last().unwrap();
    assert_eq!(back["key"], sent_back["return"]);
    assert_eq!(
        (&back["from"], &back["to"]),
        (&json!("build"), &json!("specify"))
    );
    assert_eq!(back["returned"]["act"]["by"], ada());
    let reason = back["reason"].as_str().unwrap();
    for words in [
        "revised spec diff, which Ada Reader <ada@example.com> approved on the terminal",
        &format!("criterion `{ADDED}`"),
        "at once, in order.",
    ] {
        assert!(reason.contains(words), "{words}: {reason}");
    }

    // Share it, whose part is unchanged, resumes at its station.
    assert_eq!(stays["outcome"], "stays", "{stays}");
    assert_eq!(stays["resumed"], paused[1]);
    assert_eq!(stays.get("changed"), None, "{stays}");
    let assembly = assembly_of(&yard, &share.1, (&share.0, SHARER));
    assert_eq!(assembly["station"], "build", "{assembly}");
    assert_ne!(assembly["state"], "paused");
    assert_eq!(assembly["pauses"][0]["resumed"]["act"]["by"], ada());
    assert_eq!(assembly["returns"], json!([]), "{assembly}");

    // No commit of the main's branch holds the spec diff approved before, so each part was
    // compared by the reports alone.
    let uncompared = stays["uncompared"].as_str().unwrap();
    for words in [
        "no commit of the main's branch holds the state root",
        "approved before",
        "compared by the two spec diffs' reports alone",
    ] {
        assert!(uncompared.contains(words), "{words}: {uncompared}");
    }
}

/// The commit of the main's branch that committed its `spec/` as the person first approved it.
const FIRST: &str = "4e7e4e7e4e7e4e7e4e7e4e7e4e7e4e7e4e7e4e7e";

/// The commit of the main's branch that committed its revised `spec/` once the person approved it.
const REVISED: &str = "4f7f4f7f4f7f4f7f4f7f4f7f4f7f4f7f4f7f4f7f";

/// The `spec-change` view `id` recorded by the agent of `session` in the worktree `tree`, with git
/// answering from `git`: the write's result.
fn view_in(yard: &Yard, git: &GitScenario, (tree, session): (&Scratch, &str), id: &str) -> Value {
    let input = yard.scratch.home().join("view.json");
    fs::write(&input, viewed(id).to_string()).unwrap();
    let input = input.display().to_string();
    let args = ["write", "--input", &input];
    let (code, written) = in_tree(yard, git, (tree, session), ("write", &args));
    assert_eq!(code, Some(0), "{written}");
    written
}

#[test]
fn a_sub_assembly_sent_back_by_the_revised_spec_diff_compares_its_next_view_at_the_commit_that_holds_the_revised_state()
 {
    let (yard, (shelf, shelf_git), _share, git) = split();
    sent_back(&yard, &git);
    let answered = approved_again(&yard, &git);
    assert_eq!(
        answered["subAssemblies"][0]["outcome"], "sent-back",
        "{answered}"
    );
    shelf.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf at once.",
        "appears on the shelf at once, in order.",
    );
    // The main's branch holds only the state approved first, at PINNED: the view waits.
    let waiting = view_in(&yard, &shelf_git, (&shelf, AGENT), "view-2");
    let says = waiting["part"]["says"].as_str().unwrap();
    assert!(says.contains("No commit of the main's branch"), "{says}");
    // The main commits its revised `spec/`: the next view is compared at that commit and holds.
    let revised = committing_spec(shelf_git, COMMIT, &[PINNED, REVISED]).base("revised", REVISED);
    let revised = holding(revised, ("revised", &yard.scratch), 0x5000);
    let held = view_in(&yard, &revised, (&shelf, AGENT), "view-3");
    assert_eq!(held["part"], json!({"holds": true}), "{held}");
    assert_eq!(
        assembly_of(&yard, &revised, (&shelf, AGENT))["station"],
        "build"
    );
}

#[test]
fn a_part_whose_node_changed_only_its_body_goes_back_to_specify_naming_it_and_the_other_stays() {
    // The worktree of Share it is kept to the end, which a dropped `Scratch` would remove.
    let (yard, (shelf, shelf_git), _share, git) = split();
    // The main's `spec/` as the commit of the spec diff approved before holds it.
    let first = Scratch::with_reading_list();
    at_once(&first);
    share_it(&first);
    sent_back(&yard, &git);
    // The revised spec diff gives the criterion a body and keeps its name.
    yard.scratch.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf at once.\"\n",
        "appears on the shelf at once.\"\n        body: |\n          It shows before the next \
         read.\n",
    );
    let formatted = yard.scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
    // The main's branch holds `spec/` as approved first at FIRST; the revised spec diff is approved
    // before the main commits it, so its `spec/` is read from the main's worktree.
    let answering = git.clone().base("refs/heads/develop", COMMIT);
    let answering = committing_spec(answering, COMMIT, &[FIRST]);
    let answering = holding(answering.base("first", FIRST), ("first", &first), 0x4000);
    let answered = approved_as_it_is(&yard, (&git, &answering));
    let reached = &answered["subAssemblies"];
    let (sent, stays) = (&reached[0], &reached[1]);
    assert_eq!(sent["outcome"], "sent-back", "{answered}");
    assert_eq!(sent.get("uncompared"), None, "{sent}");
    let changed = json!([{"key": ADDED, "kind": "criterion", "change": "changed",
                          "name": "A book added with a title and an author appears on the shelf \
                                   at once."}]);
    assert_eq!(sent["changed"], changed);
    let assembly = assembly_of(&yard, &shelf_git, (&shelf, AGENT));
    assert_eq!(assembly["station"], "specify", "{assembly}");
    let back = assembly["returns"].as_array().unwrap().last().unwrap();
    let reason = back["reason"].as_str().unwrap();
    assert!(reason.contains(&format!("criterion `{ADDED}`")), "{reason}");
    assert_eq!(stays["outcome"], "stays", "{stays}");
    assert_eq!(
        (stays.get("changed"), stays.get("uncompared")),
        (None, None)
    );
}

#[test]
fn a_shipped_or_dropped_sub_assembly_is_left_as_it_is_by_the_main_s_return_and_its_approval() {
    let yard = main_planned();
    let (shelf, shelf_git) = sub_at_ship(&yard);
    let (code, shipped) = merged_in(&yard, &shelf_git, (&shelf, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    let (share, share_git) = started(&yard, (SHARE, "share", SHARER));
    let drop = ["close", "--drop", "Sharing waits."];
    let (code, dropped) = in_tree(&yard, &share_git, (&share, SHARER), ("close", &drop));
    assert_eq!(code, Some(0), "{dropped}");
    let git = main_git(&yard, &[(&shelf, SUB), (&share, SHARE)]);
    let before = (snapshot(&shelf.0), snapshot(&share.0));
    let sent = sent_back(&yard, &git);
    assert_eq!(sent.get("subAssemblies"), None, "{sent}");
    let answered = approved_again(&yard, &git);
    assert_eq!(answered.get("subAssemblies"), None, "{answered}");
    let after = (snapshot(&shelf.0), snapshot(&share.0));
    assert!(after == before, "a sub-assembly's file changed");
}

#[test]
fn a_sub_assembly_no_worktree_holds_is_named_as_not_reached_by_the_main_s_return() {
    let (yard, (shelf, _), (share, _), _) = split();
    let before = snapshot(&share.0);
    let git = main_git(&yard, &[(&shelf, SUB)]);
    let sent = sent_back(&yard, &git);
    let reached = &sent["subAssemblies"];
    assert_eq!(reached[0]["outcome"], "paused", "{sent}");
    assert_eq!(reached[1]["branch"], SHARE);
    assert_eq!(reached[1]["outcome"], "unreached", "{sent}");
    let why = reached[1]["why"].as_str().unwrap();
    assert!(why.contains("no worktree on `feat/share-it`"), "{why}");
    assert!(
        snapshot(&share.0) == before,
        "the unreached sub-assembly changed"
    );
}
