//! `loft yard published` as a process: on the base branch, the `publish` view recorded in the
//! Yard Log the merge brought in, in its last stage, after its close; refused on another branch,
//! for Yard Log the base branch does not hold, and a second time, changing no file. The base
//! branch is also taken through the local branch that stands for it, and along a stack of
//! branches whose Yard Logs the tree holds.

use software_plant::GitScenario;

use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, Yard, block, closed, document, merged, on_head as on};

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

/// The message of a refusal, after asserting that it is the refusal of a branch other than the
/// base branch.
fn not_base(code: Option<i32>, refused: &serde_json::Value) -> String {
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "not-base", "{refused}");
    refused["errors"][0]["message"].as_str().unwrap().to_owned()
}

/// Asserts that the publish was recorded.
fn taken(code: Option<i32>, recorded: &serde_json::Value) {
    assert_eq!(code, Some(0), "{recorded}");
    assert_eq!(recorded["block"]["id"], "published", "{recorded}");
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
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(&yard, BRANCH);
    let message = not_base(code, &refused);
    for name in ["feat/other", "develop", BRANCH] {
        assert!(message.contains(name), "{message}");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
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
    let git = on("develop")
        .tracking("develop", "origin/develop")
        .with_config("remote.origin.url", ORIGIN);
    let yard = merged_into("origin/develop", git);
    let (code, recorded) = published(&yard, BRANCH);
    taken(code, &recorded);
}

#[test]
fn a_branch_of_another_name_is_refused_though_it_tracks_the_recorded_base_branch() {
    // git sets a branch created from `origin/develop` to track it, as each feature branch is.
    for local in ["feat/other", "dev"] {
        let git = on(local)
            .tracking(local, "origin/develop")
            .with_config("remote.origin.url", ORIGIN);
        let yard = merged_into("origin/develop", git);
        let before = snapshot(&yard.scratch.0);
        let (code, refused) = published(&yard, BRANCH);
        let message = not_base(code, &refused);
        assert!(
            message.contains(&format!("this ran on {local},")),
            "{message}"
        );
        assert!(message.contains("on a remote that git knows"), "{message}");
        assert!(
            snapshot(&yard.scratch.0) == before,
            "{local}: a file changed"
        );
    }
}

#[test]
fn a_branch_whose_upstream_is_another_branch_is_refused_naming_that_upstream() {
    let git = on("develop")
        .tracking("develop", "upstream/develop")
        .with_config("remote.origin.url", ORIGIN);
    let yard = merged_into("origin/develop", git);
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(&yard, BRANCH);
    let message = not_base(code, &refused);
    for name in ["develop", "upstream/develop", "origin/develop", BRANCH] {
        assert!(message.contains(name), "{name}: {message}");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_branch_that_tracks_nothing_takes_the_publish_for_its_name_on_a_remote_git_names() {
    let git = on("develop").with_config("remote.origin.url", ORIGIN);
    let yard = merged_into("origin/develop", git);
    let (code, recorded) = published(&yard, BRANCH);
    taken(code, &recorded);
}

#[test]
fn a_branch_that_tracks_nothing_is_refused_where_no_remote_git_names_has_the_base_branch() {
    let cases = [
        // `team` is no remote, though the base branch ends in the branch's name.
        (
            "team/develop",
            on("develop").with_config("remote.origin.url", ORIGIN),
        ),
        // git's configuration names no remote at all.
        ("origin/develop", on("develop")),
    ];
    for (base, git) in cases {
        let yard = merged_into(base, git);
        let before = snapshot(&yard.scratch.0);
        let (code, refused) = published(&yard, BRANCH);
        let message = not_base(code, &refused);
        assert!(message.contains(base), "{message}");
        assert!(
            snapshot(&yard.scratch.0) == before,
            "{base}: a file changed"
        );
    }
}

#[test]
fn a_branch_cut_from_a_feature_branch_takes_its_publish_where_both_were_merged() {
    let mut yard = stacked(&[], on("develop"));
    let (code, recorded) = published(&yard, BRANCH);
    taken(code, &recorded);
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
    let git = on("develop")
        .tracking("develop", "origin/develop")
        .with_config("remote.origin.url", ORIGIN);
    let yard = stacked(&["--base", "origin/develop"], git);
    let (code, recorded) = published(&yard, BRANCH);
    taken(code, &recorded);
}

#[test]
fn a_branch_the_stack_does_not_reach_is_refused_naming_the_branches_followed() {
    let yard = stacked(&[], on("feat/other"));
    let (code, refused) = published(&yard, BRANCH);
    let message = not_base(code, &refused);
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
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(&yard, BRANCH);
    let message = not_base(code, &refused);
    // The search ends at the first Yard Log it would follow again: each branch is named once.
    for name in [PARENT, BRANCH] {
        assert_eq!(message.matches(name).count(), 1, "{name}: {message}");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_stack_base_recorded_on_a_remote_git_names_leads_to_the_tree_s_yard_log_of_that_branch() {
    let mut yard = Yard::with_spec();
    closed(&mut yard, on(PARENT), "s1", &[]);
    let child = ["--base", "origin/feat/parent"];
    closed(&mut yard, on(BRANCH), "s3", &child);
    // Where git's configuration names no remote `origin`, the base branch leads nowhere.
    yard.git = on("develop");
    let (code, refused) = published(&yard, BRANCH);
    not_base(code, &refused);
    yard.git = on("develop").with_config("remote.origin.url", ORIGIN);
    let (code, recorded) = published(&yard, BRANCH);
    taken(code, &recorded);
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
        yard.git = on("develop").with_config("remote.origin.url", ORIGIN);
        let (code, refused) = published(&yard, BRANCH);
        let message = not_base(code, &refused);
        assert_eq!(message.matches("feat/b").count(), 1, "{back}: {message}");
    }
}

#[test]
fn a_branch_whose_upstream_is_a_local_branch_of_another_name_is_refused() {
    // `git switch -c parent --track feat/parent`: `feat` is no remote.
    let git = on("parent")
        .tracking("parent", PARENT)
        .with_config("remote.origin.url", ORIGIN);
    let yard = merged_into(PARENT, git);
    let before = snapshot(&yard.scratch.0);
    let (code, refused) = published(&yard, BRANCH);
    let message = not_base(code, &refused);
    assert!(message.contains("this ran on parent,"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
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
