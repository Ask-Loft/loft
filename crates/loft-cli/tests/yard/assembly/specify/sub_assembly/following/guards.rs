//! The guards that hold a rebase, a merge or a pull of an Assembly's base, through the Claude Yard
//! hook and Codex's native hook, with git as the simulator scripts it: at Build one is denied while
//! a task is active, naming the task, and with none is not denied for a task; at Specify, QA and
//! Ship one is denied, saying to ask the person with a base-move question, until they answer one
//! with a rebase for what it brings or a later commit. A git command that brings no base goes
//! through. While a rebase or a merge is stopped, an edit of a file under `spec/` that git holds as
//! unmerged goes through, an edit of one it does not is denied as before outside Specify, and
//! continuing goes through.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{
    ABSENT_PATH, FETCHED, MOVED, OWN, TIP, absent_changed, answered_with, asking, at_qa, touching,
    tracking,
};
use crate::common::served::{Served, served};
use crate::common::yard::claude::{PRODUCT, denied, guards, hook, input, running};
use crate::common::yard::events::{dir, post};
use crate::common::yard::{EPOCH_TEXT, Yard};
use crate::yard::assembly::{planned, specifying, started_with, work};
use crate::yard::codex;

/// The base as git last fetched it, as an agent names it.
pub(super) const BASE: &str = "origin/develop";

/// A rebase, a merge and a pull that each bring the base into the branch.
const BRINGING: [&str; 3] = [
    "git rebase origin/develop",
    "git fetch origin && git merge --no-ff develop",
    "git pull --rebase origin develop",
];

/// The index entry of an unmerged path.
const BLOB: &str = "e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1";

/// The reason the Claude Yard hook denies session `s1`'s main agent `command` with, where it does.
pub(super) fn denial(yard: &Yard, command: &str) -> Option<String> {
    denied(&hook(yard, &running(yard, command), None)).map(str::to_owned)
}

/// The reason the Claude Yard hook denies session `s1`'s main agent an edit of `path` with, from
/// the tree's top, where it does.
pub(super) fn edit_denial(yard: &Yard, path: &str) -> Option<String> {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!("Edit");
    start["tool_input"] = json!({"file_path": yard.scratch.0.join(path).display().to_string()});
    denied(&hook(yard, &start, None)).map(str::to_owned)
}

/// An Assembly at Build whose plan the person approved, in a repository whose local `develop`
/// tracks `origin/develop`.
pub(super) fn at_build() -> Yard {
    let mut yard = planned(Yard::with_spec());
    yard.git = tracking(yard.git.clone());
    yard
}

/// [`at_build`], its tree's `spec/` changed since the person approved the spec diff, so that a
/// commit of it holds a state root other than the pinned one.
fn changed_at_build() -> Yard {
    let yard = at_build();
    absent_changed(&yard.scratch);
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
fn a_rebase_merge_or_pull_of_the_base_mid_task_is_denied_naming_the_task_and_not_for_a_task_with_none()
 {
    let yard = at_build();
    let _served = served(&yard);
    // With no task active, a move measured as changing nothing agreed goes through, and one that
    // cannot be measured, after a fetch of the same call or by a pull, is refused for that alone.
    let unasked = |command| denial(&yard, command).map(|it| says(&it, &["`follow-base-unasked`"]));
    assert_eq!(BRINGING.map(unasked), [None, Some(true), Some(true)]);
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
    let refused =
        |rule: &str, times| vec![(format!("follow-base-{rule}"), "refused".into()); times];
    let recorded = [refused("unasked", 2), refused("mid-task", 3)];
    assert_eq!(guards(&yard), recorded.concat());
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
pub(super) fn conflicted(git: GitScenario) -> GitScenario {
    git.with("UU", PRODUCT).unmerged("100644", BLOB, 2, PRODUCT)
}

/// `git` stopped in a rebase of the branch onto [`TIP`], which the base as last fetched holds and
/// the branch, at [`OWN`], did not: it replays [`OWN`], which changes `replays`.
fn rebasing_base(git: GitScenario, replays: &[&str]) -> GitScenario {
    (git.rebasing(OWN, "refs/heads/feat/shelf").onto(TIP, OWN))
        .ancestry(TIP, FETCHED, true)
        .ancestry(TIP, OWN, false)
        .changing(OWN, replays)
}

/// [`tracking`] `git` stopped in a merge of [`TIP`], which the base as last fetched holds and the
/// branch does not.
pub(super) fn merging_base(git: GitScenario) -> GitScenario {
    (tracking(git).merging(TIP))
        .ancestry(TIP, FETCHED, true)
        .ancestry(TIP, "HEAD", false)
}

#[test]
fn while_a_rebase_of_the_base_is_stopped_an_unmerged_spec_file_is_edited_staged_and_the_rebase_continued()
 {
    let mut yard = at_build();
    yard.git = conflicted(rebasing_base(yard.git.clone(), &["src/shelf.rs"]));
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
pub(super) fn spec_edit_heard(yard: &Yard, served: &Served, call: &str) {
    let edit = json!({"session": "s1", "dir": dir(yard), "at": EPOCH_TEXT, "kind": "tool.start",
                      "tool": "Edit", "call": call, "spec": true});
    post(served, &[edit]);
}

#[test]
fn a_stopped_rebase_of_the_base_is_resolved_in_spec_then_in_code_staged_and_continued_with_no_breach()
 {
    let mut yard = at_build();
    let checked_out = yard.git.clone().committed("c0", &["src/shelf.rs"]);
    yard.git = conflicted(rebasing_base(checked_out.clone(), &["src/shelf.rs"]))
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
fn a_commit_made_while_a_rebase_of_the_base_is_stopped_that_holds_a_spec_path_it_does_not_bring_is_kept()
 {
    let mut yard = changed_at_build();
    let checked_out = yard.git.clone().committed("c0", &["src/shelf.rs"]);
    yard.git = conflicted(rebasing_base(checked_out.clone(), &["src/shelf.rs"]));
    let _served = served(&yard);
    let mut start = running(&yard, "git add spec/ && git commit --no-edit");
    start["tool_use_id"] = json!("t1");
    assert_eq!(denied(&hook(&yard, &start, None)), None);
    // The commit holds a file under `spec/` beside the unmerged one, changed through the shell.
    yard.git = checked_out.moved("c1", "commit: Shelve books", &[PRODUCT, ABSENT_PATH]);
    let mut finished = start;
    finished["hook_event_name"] = json!("PostToolUse");
    hook(&yard, &finished, None);
    let kept = ("spec-outside-specify".to_owned(), "recorded".to_owned());
    assert_eq!(guards(&yard), vec![kept]);
}

#[test]
fn a_commit_that_continues_a_stopped_rebase_of_the_base_is_not_refused_as_one_that_changes_spec() {
    let mut yard = changed_at_build();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let _served = served(&yard);
    let commit = "git commit --no-edit";
    let reason = denial(&yard, commit).expect("with nothing stopped, the commit is denied");
    assert!(reason.contains("`spec-outside-specify`"), "{reason}");
    let unstopped = yard.git.clone();
    // The commit holds the resolution of the commit the rebase replays, staged before.
    yard.git = rebasing_base(unstopped.clone(), &[PRODUCT]);
    assert_eq!(denial(&yard, commit), None);
    // A path under `spec/` the rebase does not bring is held as with nothing stopped.
    yard.git = rebasing_base(unstopped.clone(), &["src/shelf.rs"]);
    let reason = denial(&yard, commit).expect("a path the rebase does not bring is denied");
    assert!(reason.contains("`spec-outside-specify`"), "{reason}");
    // A rebase onto a commit the branch held already, as of its own commits, brings no base.
    yard.git = rebasing_base(unstopped, &[PRODUCT]).ancestry(TIP, OWN, true);
    let reason = denial(&yard, commit).expect("a rebase that brings no base lifts nothing");
    assert!(reason.contains("`spec-outside-specify`"), "{reason}");
}

/// A commit of another branch than the base, which a merge brings into the branch.
const FEATURE_HEAD: &str = "f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0";

#[test]
fn a_commit_of_spec_while_a_merge_of_a_branch_other_than_the_base_is_stopped_is_refused_as_before()
{
    let mut yard = changed_at_build();
    // `git merge feat/lend` brings no base, so no rule of following the base holds it; it stops
    // on a conflict, and `spec/` is changed and staged through the shell.
    yard.git = (yard.git.clone().with("M ", PRODUCT))
        .merging(FEATURE_HEAD)
        .ancestry(FEATURE_HEAD, FETCHED, false)
        .ancestry(FEATURE_HEAD, "develop", false);
    let _served = served(&yard);
    // Staged in the same call, what the commit holds cannot be read before it runs.
    for command in [
        "git commit --no-edit",
        "git add spec/ && git commit --no-edit",
    ] {
        let reason = denial(&yard, command);
        assert!(
            (reason.as_deref()).is_some_and(|reason| reason.contains("`spec-outside-specify`")),
            "the commit that concludes a merge of another branch changes `spec/` at `build`: \
             {command}: {reason:?}"
        );
    }
    // A merge of the base, stopped, is concluded with no refusal.
    yard.git = merging_base(yard.git.clone());
    assert_eq!(denial(&yard, "git add spec/ && git commit --no-edit"), None);
}

#[test]
fn a_commit_that_concludes_a_stopped_cherry_pick_and_changes_spec_at_build_is_refused() {
    let mut yard = changed_at_build();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let _served = served(&yard);
    // With nothing stopped, a commit staged in the same call is judged once it is made.
    let staged = "git add spec/ && git commit --no-edit";
    assert_eq!(denial(&yard, staged), None, "with nothing stopped");
    yard.git = yard.git.clone().picking(FEATURE_HEAD);
    for command in ["git commit --no-edit", staged] {
        let reason = denial(&yard, command);
        assert!(
            (reason.as_deref()).is_some_and(|reason| reason.contains("`spec-outside-specify`")),
            "the commit that concludes a cherry-pick changes `spec/` at `build`: {command}: \
             {reason:?}"
        );
    }
}

#[test]
fn a_commit_that_continues_a_stopped_rebase_of_the_base_at_specify_is_not_refused_as_one_that_changes_spec()
 {
    let mut yard = specifying(Yard::with_spec());
    yard.git = tracking(yard.git.clone()).with("M ", PRODUCT);
    let served = served(&yard);
    let commit = "git commit --no-edit";
    let unstopped = denial(&yard, commit);
    spec_edit_heard(&yard, &served, "e1");
    let code = edit_denial(&yard, "src/shelf.rs");
    assert!(
        code.as_deref()
            .is_some_and(|code| code.contains("`code-in-spec`")),
        "with nothing stopped, a code edit in `spec` is denied: {code:?}"
    );
    yard.git = rebasing_base(yard.git.clone(), &[PRODUCT, "src/shelf.rs"]);
    let reason = denial(&yard, commit);
    assert_eq!(
        reason, None,
        "a commit while the rebase is stopped continues it, at any station (with nothing \
         stopped: {unstopped:?})"
    );
    // The rebase stops on a conflict in a code file too, which the agent resolves in `spec`.
    yard.git =
        (yard.git.clone().with("UU", "src/shelf.rs")).unmerged("100644", BLOB, 2, "src/shelf.rs");
    assert_eq!(edit_denial(&yard, "src/shelf.rs"), None);
}

#[test]
fn a_rebase_or_merge_of_the_base_named_by_a_commit_or_fetch_head_mid_task_is_denied() {
    let mut yard = at_build();
    let _served = served(&yard);
    working(&yard);
    // The fetched base's tip, named by its id or as git's FETCH_HEAD after `git fetch origin
    // develop`, which the branch lacks.
    yard.git = (yard.git.clone().ancestry(TIP, FETCHED, true))
        .ancestry(TIP, "HEAD", false)
        .ancestry("FETCH_HEAD", FETCHED, true)
        .ancestry("FETCH_HEAD", "HEAD", false);
    // A revision the shell expands cannot be read, so it counts as the base.
    let brought = [
        format!("git rebase {TIP}"),
        "git fetch origin develop && git merge FETCH_HEAD".to_owned(),
        "git rebase $(git rev-parse origin/develop)".to_owned(),
        "git merge \"$BASE\"".to_owned(),
    ];
    let let_through: Vec<&String> = (brought.iter())
        .filter(|command| {
            let reason = denial(&yard, command);
            let named = ["`follow-base-mid-task`", "the task `work` (\"Build it\")"];
            !reason.is_some_and(|reason| says(&reason, &named))
        })
        .collect();
    assert!(
        let_through.is_empty(),
        "brings the base mid-task: {let_through:?}"
    );
    // A commit the base does not hold brings none.
    assert_eq!(denial(&yard, "git rebase -i HEAD~2"), None);
}

#[test]
fn a_rebase_or_merge_of_the_base_after_a_fetch_in_the_same_call_mid_task_is_denied_though_the_branch_held_what_it_named_before()
 {
    let mut yard = at_build();
    let _served = served(&yard);
    working(&yard);
    // The branch holds the base as last fetched, and what `FETCH_HEAD` named after the last
    // fetch: the fetch the call runs first moves both on before the rebase or the merge reads them.
    yard.git = (yard.git.clone().ancestry(BASE, "HEAD", true))
        .ancestry("develop", "HEAD", true)
        .ancestry("FETCH_HEAD", FETCHED, true)
        .ancestry("FETCH_HEAD", "HEAD", true);
    let let_through: Vec<&str> = [
        "git fetch origin develop && git merge FETCH_HEAD",
        "git fetch origin && git rebase origin/develop",
    ]
    .into_iter()
    .filter(|command| {
        let named = ["`follow-base-mid-task`", "the task `work` (\"Build it\")"];
        !denial(&yard, command).is_some_and(|reason| says(&reason, &named))
    })
    .collect();
    assert!(
        let_through.is_empty(),
        "brings the newly fetched base mid-task: {let_through:?}"
    );
}

#[test]
fn at_specify_while_a_rebase_of_the_base_is_stopped_a_code_file_git_holds_as_merged_is_denied_in_spec()
 {
    let mut yard = specifying(Yard::with_spec());
    // The rebase stopped on a conflict in the spec file alone.
    yard.git = conflicted(rebasing_base(tracking(yard.git.clone()), &[PRODUCT]));
    let served = served(&yard);
    spec_edit_heard(&yard, &served, "e1");
    let code = edit_denial(&yard, "src/lend.rs");
    assert!(
        (code.as_deref()).is_some_and(|code| code.contains("`code-in-spec`")),
        "a code file the rebase does not hold as unmerged is edited in `spec`: {code:?}"
    );
}

#[test]
fn while_a_merge_of_the_base_is_stopped_at_qa_an_unmerged_spec_file_is_edited_and_the_merge_continued()
 {
    let mut yard = at_qa();
    yard.git = conflicted(merging_base(yard.git.clone()));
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
