//! A sub-assembly's part while no commit of the main's branch holds the state root of the main's
//! approved spec diff, as between the person's approval and the main's commit of `spec/`: a
//! `spec-change` view passes nothing and names no node, and its comparison says which branch and
//! state root it waits for and when the main goes back to Specify instead; the brief at Specify
//! says so. Once the main commits `spec/` at that state, the next view is compared with the part
//! as that commit holds it, with no return of the main and no new approval. Where git cannot
//! search the main's branch, as where it gives no merge base, fails to give one, or a rebase is
//! stopped in the main's worktree, the view and the brief say why, advise no return, and say to go
//! on once git can search it.

use serde_json::json;
use software_plant::GitScenario;

use super::{
    MAIN, PINNED, UNREADABLE, at_once, committing_spec, fetched_merge_base_failing, main_planned,
    merge_base_failing, pinned_root, read, rebase_stopped, sub_brief, sub_started, viewed,
    write_in,
};
use crate::common::base::COMMIT;

#[test]
fn a_view_recorded_before_the_main_commits_its_approved_state_passes_nothing_and_says_what_it_waits_for()
 {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let uncommitted = committing_spec(git.clone(), COMMIT, &[]);
    at_once(&sub);
    let (code, written) = write_in(&yard, &uncommitted, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let part = &written["part"];
    assert_eq!(part["holds"], false, "{part}");
    assert_eq!(
        part.get("differs"),
        None,
        "no node is named as differing: {part}"
    );
    let says = part["says"].as_str().unwrap();
    let root = pinned_root(&yard);
    for words in [
        &format!("No commit of the main's branch `{MAIN}` holds the state root `{root}`"),
        "the gate spec approved stays unpassed",
        "as after a rebase that brought a change of `spec/` from the base",
        "send the main Assembly back to Specify",
    ] {
        assert!(says.contains(words), "{words}: {says}");
    }
    let assembly = &read(&yard, &uncommitted, &sub)["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "specify", "{assembly}");
    assert_eq!(assembly["gates"][1].get("passed"), None, "{assembly}");
    // The main commits its `spec/` at the approved state: the next view is compared and holds.
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view-2"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}), "{written}");
    assert_eq!(
        read(&yard, &git, &sub)["yardLog"]["assembly"]["station"],
        "build"
    );
    let main = &yard.read("s1", &[])["yardLog"]["assembly"];
    assert_eq!(main["returns"], json!([]), "{main}");
    assert_eq!(main["pins"].as_array().map(Vec::len), Some(1), "{main}");
}

#[test]
fn the_brief_at_specify_says_that_no_commit_of_the_main_s_branch_holds_its_approved_state_yet() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let uncommitted = committing_spec(git, COMMIT, &[]);
    let briefed = sub_brief(&yard, &uncommitted, &sub);
    let text = briefed["text"].as_str().unwrap();
    let root = pinned_root(&yard);
    let unheld = format!(
        "pinned at the state root `{root}`, which no commit of the main's branch `{MAIN}` holds \
         yet"
    );
    assert!(text.contains(&unheld), "{text}");
    // It names no commit to read the part from, and says to wait for the main's.
    let wait = "wait for that commit, then bring each node of it onto the branch";
    assert!(text.contains(wait), "{text}");
    assert!(!text.contains("git show"), "{text}");
}

/// Words that say why git cannot search a branch.
type Why = &'static [&'static str];

/// `git`, as the sub-assembly's worktree sees it, in each way git cannot search the main's branch,
/// with the words that say why: where git gives no merge base with the base, where it fails to give
/// one, and where a rebase is stopped in the main's worktree.
fn unsearchable(git: &GitScenario) -> [(GitScenario, Why); 3] {
    [
        (
            git.clone().unrelated("refs/heads/develop"),
            &["git gives the branch no merge base with its base `develop` as it last fetched it"],
        ),
        (
            merge_base_failing(git.clone()),
            &[
                "git could not give the branch's merge base with its base `develop`: ",
                UNREADABLE,
            ],
        ),
        (
            rebase_stopped(git.clone(), MAIN, PINNED),
            &[
                "a rebase is stopped in its worktree, and the branch's commits are searched once \
                 it ends",
            ],
        ),
    ]
}

#[test]
fn where_git_cannot_search_the_main_s_branch_the_brief_says_why_and_to_bring_the_part_once_it_can()
{
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let root = pinned_root(&yard);
    let unsearched = format!(
        "pinned at the state root `{root}`, for which git could not search the main's branch \
         `{MAIN}`: "
    );
    let once = "Once git can search the main's branch, bring each node of the part onto the branch \
                as the commit that holds that state has it";
    for (unsearchable, why) in unsearchable(&git) {
        let briefed = sub_brief(&yard, &unsearchable, &sub);
        let text = briefed["text"].as_str().unwrap();
        for words in why.iter().chain([&unsearched.as_str(), &once]) {
            assert!(text.contains(words), "{words}: {text}");
        }
        assert!(!text.contains("holds yet"), "{text}");
        assert!(!text.contains("git show"), "{text}");
    }
}

#[test]
fn where_git_cannot_search_the_main_s_branch_a_view_says_why_names_no_node_and_advises_no_return() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let root = pinned_root(&yard);
    at_once(&sub);
    // git's failure to give every merge base fails the sub-assembly's own as well, so its view is
    // not computed and no part is checked; the next test fails the main's alone.
    let [unrelated, _, rebasing] = unsearchable(&git);
    for (number, (unsearchable, why)) in [unrelated, rebasing].iter().enumerate() {
        let view = viewed(&format!("view-{number}"));
        let (code, written) = write_in(&yard, unsearchable, &sub, &view, &[]);
        assert_eq!(code, Some(0), "{written}");
        let part = &written["part"];
        assert_eq!(part["holds"], false, "{part}");
        assert_eq!(part.get("differs"), None, "{part}");
        let says = part["says"].as_str().unwrap();
        let searched = format!(
            "git could not search the main's branch `{MAIN}` for the commit that holds the state \
             root `{root}` of its approved spec diff: "
        );
        let again = "Record the view again once git can.";
        for words in why.iter().chain([&searched.as_str(), &again]) {
            assert!(says.contains(words), "{words}: {says}");
        }
        assert!(!says.contains("back to Specify"), "{says}");
        let assembly = &read(&yard, unsearchable, &sub)["yardLog"]["assembly"];
        assert_eq!(assembly["station"], "specify", "{assembly}");
        assert_eq!(assembly["gates"][1].get("passed"), None, "{assembly}");
    }
}

#[test]
fn where_git_fails_to_give_the_main_s_merge_base_a_view_says_why_names_no_node_and_advises_no_return()
 {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let root = pinned_root(&yard);
    at_once(&sub);
    // git gives the sub-assembly's own view its merge bases, and fails the main's alone.
    let failing = fetched_merge_base_failing(git);
    let (code, written) = write_in(&yard, &failing, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let part = &written["part"];
    assert_eq!(part["holds"], false, "{part}");
    assert_eq!(
        part.get("differs"),
        None,
        "no node is named as differing: {part}"
    );
    let says = part["says"].as_str().unwrap();
    let searched = format!(
        "git could not search the main's branch `{MAIN}` for the commit that holds the state root \
         `{root}` of its approved spec diff: "
    );
    for words in [
        searched.as_str(),
        "git could not give the branch's merge base with its base `develop`: ",
        UNREADABLE,
        "Record the view again once git can.",
    ] {
        assert!(says.contains(words), "{words}: {says}");
    }
    assert!(!says.contains("back to Specify"), "{says}");
    let assembly = &read(&yard, &failing, &sub)["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "specify", "{assembly}");
    assert_eq!(assembly["gates"][1].get("passed"), None, "{assembly}");
}
