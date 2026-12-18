//! `loft yard published` as a process: on the base branch, the `publish` view recorded in the
//! Yard Log the merge brought in, in its last stage, after its close; refused on another branch,
//! for Yard Log the base branch does not hold, and a second time, changing no file. The base
//! branch is also taken through the local branch that stands for it, and along a stack of
//! branches whose Yard Logs the tree holds.

use software_plant::GitScenario;

use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, BRANCH, Yard, block, closed, document, merged, on_head as on};

/// The address of the remote `origin`, which no call reaches.
const ORIGIN: &str = "https://example.com/shelf.git";

/// The feature branch [`BRANCH`] is cut from where the two are stacked.
const PARENT: &str = "feat/parent";

/// The Reading List's tree with the closed Yard Log of [`BRANCH`], opened with the base branch
/// `base`, now on the branch `git` gives.
fn merged_into(base: &str, git: GitScenario) -> Yard {
    let mut yard = Yard::with_spec();
    closed(&mut yard, on(BRANCH), "s1", &["--base", base]);
    yard.git = git;
    yard
}

/// The Reading List's tree with the closed Yard Logs of [`PARENT`], opened with `parent` as its
/// first write's extra arguments, and of [`BRANCH`], cut from it, now on the branch `git` gives.
fn stacked(parent: &[&str], git: GitScenario) -> Yard {
    let mut yard = Yard::with_spec();
    closed(&mut yard, on(PARENT), "s1", parent);
    closed(&mut yard, on(BRANCH).cut_from(PARENT), "s3", &[]);
    yard.git = git;
    yard
}

/// git on `branch`, whose configuration names the remote `origin`.
fn with_origin(branch: &str) -> GitScenario {
    on(branch).with_config("remote.origin.url", ORIGIN)
}

/// [`with_origin`], where `branch` tracks `upstream`.
fn tracking(branch: &str, upstream: &str) -> GitScenario {
    with_origin(branch).tracking(branch, upstream)
}

/// The message of the refusal of a publish for [`BRANCH`] in `yard`, after asserting that it is
/// the refusal of a branch other than the base branch and that it changed no file.
fn not_base(yard: &Yard) -> String {
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(yard, BRANCH);
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "not-base", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap().to_owned();
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a file changed: {message}"
    );
    message
}

/// The document of a publish for [`BRANCH`] in `yard`, after asserting that it was recorded.
fn taken(yard: &Yard) -> serde_json::Value {
    let (code, recorded) = published(yard, BRANCH);
    assert_eq!(code, Some(0), "{recorded}");
    assert_eq!(recorded["block"]["id"], "published", "{recorded}");
    recorded
}

fn published(yard: &Yard, branch: &str) -> (Option<i32>, serde_json::Value) {
    let output = yard.run(&[
        "published",
        "--branch",
        branch,
        "--session",
        "s2",
        "--note",
        "Published.",
    ]);
    (output.status.code(), document("published", &output))
}

#[test]
fn a_publish_is_recorded_after_the_close_as_a_publish_view_holding_loft_s_report() {
    let mut yard = merged();
    let (code, recorded) = published(&yard, BRANCH);
    assert_eq!(code, Some(0), "{recorded}");
    assert_eq!(recorded["outcome"], "recorded");
    assert_eq!(recorded["branch"], BRANCH);
    assert_eq!(recorded["block"]["id"], "published");
    let status = yard.loft(&["status"]);
    yard.git = on(BRANCH);
    let read = yard.read("s1", &["--reports"]);
    let body = &block(&read, "published")["version"]["body"];
    assert_eq!(body["view"], "publish");
    assert_eq!(body["note"], "Published.");
    assert_eq!(body["recorded"]["branch"], "develop");
    assert_eq!(body["report"]["status"], status);
    let last = read["stages"].as_array().unwrap().last().unwrap();
    let blocks = last["blocks"].as_array().unwrap();
    assert_eq!(blocks.last().unwrap()["id"], "published");
}

#[test]
fn yard_log_reads_as_closed_as_before_with_the_publish_after_its_close() {
    let mut yard = merged();
    yard.git = on(BRANCH);
    let before = yard.read("s1", &[]);
    yard.git = on("develop");
    published(&yard, BRANCH);
    yard.git = on(BRANCH);
    let after = yard.read("s1", &[]);
    assert_eq!(after["yardLog"]["closed"], before["yardLog"]["closed"]);
    assert_eq!(after["yardLog"]["closedBy"], "agent");
    let at = |read: &serde_json::Value| read["yardLog"]["closed"]["revision"].as_u64().unwrap();
    let publish = block(&after, "published")["version"]["act"]["revision"]
        .as_u64()
        .unwrap();
    assert!(publish > at(&after));
}

#[test]
fn a_publish_on_a_branch_other_than_the_base_branch_is_refused_naming_the_three_branches() {
    let mut yard = merged();
    yard.git = on("feat/other");
    let message = not_base(&yard);
    for name in ["feat/other", "develop", BRANCH] {
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn a_publish_for_yard_log_the_base_branch_does_not_hold_is_refused() {
    let yard = merged();
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(&yard, "feat/none");
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "absent");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("feat/none"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_branch_whose_upstream_is_the_recorded_base_branch_of_its_name_takes_the_publish() {
    let yard = merged_into("origin/develop", tracking("develop", "origin/develop"));
    taken(&yard);
}

#[test]
fn a_branch_of_another_name_is_refused_though_it_tracks_the_recorded_base_branch() {
    // git sets a branch created from `origin/develop` to track it, as each feature branch is.
    for local in ["feat/other", "dev"] {
        let yard = merged_into("origin/develop", tracking(local, "origin/develop"));
        let message = not_base(&yard);
        assert!(
            message.contains(&format!("this ran on {local},")),
            "{message}"
        );
        assert!(message.contains("on a remote that git knows"), "{message}");
    }
}

#[test]
fn a_branch_whose_upstream_is_another_branch_is_refused_naming_that_upstream() {
    let yard = merged_into("origin/develop", tracking("develop", "upstream/develop"));
    let message = not_base(&yard);
    // The branch of the name the recorded branch gives is refused too, so the hint names the
    // upstream it would need.
    let hint = "on a remote that git knows and that tracks it or no branch";
    assert!(message.contains(hint), "{message}");
    for name in ["develop", "upstream/develop", "origin/develop", BRANCH] {
        assert!(message.contains(name), "{name}: {message}");
    }
}

#[test]
fn a_branch_that_tracks_nothing_takes_the_publish_for_its_name_on_a_remote_git_names() {
    taken(&merged_into("origin/develop", with_origin("develop")));
}

#[test]
fn a_branch_that_tracks_nothing_is_refused_where_no_remote_git_names_has_the_base_branch() {
    let cases = [
        // `team` is no remote, though the base branch ends in the branch's name.
        ("team/develop", with_origin("develop")),
        // git's configuration names no remote at all.
        ("origin/develop", on("develop")),
    ];
    for (base, git) in cases {
        let message = not_base(&merged_into(base, git));
        assert!(message.contains(base), "{message}");
    }
}

#[test]
fn a_branch_cut_from_a_feature_branch_takes_its_publish_where_both_were_merged() {
    let mut yard = stacked(&[], on("develop"));
    let recorded = taken(&yard);
    assert_eq!(recorded["branch"], BRANCH);
    yard.git = on(BRANCH);
    let read = yard.read("s3", &[]);
    assert_eq!(read["yardLog"]["base"], PARENT);
    let body = &block(&read, "published")["version"]["body"];
    assert_eq!(body["view"], "publish");
    assert_eq!(body["recorded"]["branch"], "develop");
}

#[test]
fn a_base_branch_along_the_stack_is_taken_through_the_branch_that_tracks_it() {
    let git = tracking("develop", "origin/develop");
    taken(&stacked(&["--base", "origin/develop"], git));
}

#[test]
fn a_branch_the_stack_does_not_reach_is_refused_naming_the_branches_followed() {
    let message = not_base(&stacked(&[], on("feat/other")));
    for name in ["feat/other", PARENT, "develop", BRANCH] {
        assert!(message.contains(name), "{name}: {message}");
    }
}

#[test]
fn base_branches_that_lead_back_to_a_followed_yard_log_end_the_search_and_are_refused() {
    let mut yard = Yard::with_spec();
    closed(&mut yard, on(PARENT), "s1", &["--base", BRANCH]);
    closed(&mut yard, on(BRANCH), "s3", &["--base", PARENT]);
    yard.git = on("develop");
    let message = not_base(&yard);
    // The search ends at the first Yard Log it would follow again: each branch is named once.
    for name in [PARENT, BRANCH] {
        assert_eq!(message.matches(name).count(), 1, "{name}: {message}");
    }
}

#[test]
fn a_stack_base_recorded_on_a_remote_git_names_leads_to_the_tree_s_yard_log_of_that_branch() {
    let mut yard = Yard::with_spec();
    closed(&mut yard, on(PARENT), "s1", &[]);
    let child = ["--base", "origin/feat/parent"];
    closed(&mut yard, on(BRANCH), "s3", &child);
    // Where git's configuration names no remote `origin`, the base branch leads nowhere.
    yard.git = on("develop");
    not_base(&yard);
    yard.git = with_origin("develop");
    taken(&yard);
}

#[test]
fn base_branches_that_lead_back_to_a_yard_log_followed_by_either_name_end_the_search() {
    // `feat/c` leads back to the Yard Log of `feat/b`, by its own name or by its name on `origin`.
    for back in ["feat/b", "origin/feat/b"] {
        let mut yard = Yard::with_spec();
        closed(&mut yard, on(BRANCH), "s1", &["--base", PARENT]);
        closed(&mut yard, on(PARENT), "s3", &["--base", "feat/b"]);
        closed(&mut yard, on("feat/b"), "s4", &["--base", "feat/c"]);
        closed(&mut yard, on("feat/c"), "s5", &["--base", back]);
        yard.git = with_origin("develop");
        let message = not_base(&yard);
        assert_eq!(message.matches("feat/b").count(), 1, "{back}: {message}");
    }
}

#[test]
fn a_base_branch_naming_a_branch_since_renamed_leads_to_its_yard_log_under_the_new_name() {
    // `git branch -m feat/parent feat/renamed` after `BRANCH` was cut, with its Yard Log moved
    // along: the root records the former name as its branch until a write records the new one,
    // and as the name it was opened with after.
    const RENAMED: &str = "feat/renamed";
    for written in [false, true] {
        let mut yard = Yard::with_spec();
        yard.git = on(PARENT);
        yard.write("s1", ASK, &[]);
        closed(&mut yard, on(BRANCH).cut_from(PARENT), "s3", &[]);
        let folders = yard.scratch.0.join(".yard");
        std::fs::rename(folders.join(PARENT), folders.join(RENAMED)).unwrap();
        if written {
            yard.git = on(RENAMED);
            yard.write("s1", ASK, &[]);
            let read = yard.read("s1", &[]);
            assert_eq!(read["yardLog"]["openedAs"], PARENT, "{read}");
        }
        yard.git = on("develop");
        taken(&yard);
    }
}

#[test]
fn a_branch_whose_upstream_is_a_local_branch_of_another_name_is_refused() {
    // `git switch -c parent --track feat/parent`: `feat` is no remote.
    let message = not_base(&merged_into(PARENT, tracking("parent", PARENT)));
    assert!(message.contains("this ran on parent,"), "{message}");
}

#[test]
fn a_second_publish_after_the_close_is_refused_and_changes_no_file() {
    let yard = merged();
    published(&yard, BRANCH);
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(&yard, BRANCH);
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "recorded");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}
