//! The base a run checks against, and the history the check reads through git, as the git
//! simulator scripts it.

use loft_ports::git::BaseRefusal;
use plant_branch_rules::{History, base_of, read};
use software_plant::GitScenario;

use crate::fixture::{Scratch, commit, simulated};

const MANIFEST: &str =
    "[package]\nname = \"loft-cli\"\nversion = \"2.5.0\"\n\n[dependencies]\nversion = \"9\"\n";

#[test]
fn without_base_the_base_is_the_pull_request_s_branch_on_origin_and_develop_elsewhere() {
    assert_eq!(
        base_of(None, Some("develop-2.5".to_owned())),
        "origin/develop-2.5"
    );
    assert_eq!(base_of(None, Some(String::new())), "develop");
    assert_eq!(base_of(None, None), "develop");
}

#[test]
fn base_names_the_base_in_place_of_the_default() {
    assert_eq!(
        base_of(Some("main".to_owned()), Some("develop".to_owned())),
        "main"
    );
}

#[test]
fn the_history_is_the_branch_s_commits_their_paths_the_changelog_and_loft_s_version() {
    let scratch = Scratch::new("history");
    let scenario = GitScenario::clean_on("feature")
        .base("develop", "b0")
        .committed_after("b0", "c1", "commit c1", &["spec/a.yaml"])
        .committed_after(
            "b0",
            "c2",
            "commit c2",
            &["crates/x/src/lib.rs", "docs/x.md"],
        )
        .shown("b0", "CHANGELOG.md", "## 2.4.4\n")
        .shown("HEAD", "CHANGELOG.md", "## 2.5.0\n## 2.4.4\n")
        .shown("HEAD", "crates/loft-cli/Cargo.toml", MANIFEST);
    let git = simulated(&scenario, scratch.path());
    assert_eq!(
        read(&git, scratch.path(), "develop").unwrap(),
        History {
            commits: vec![
                commit("c1", &["spec/a.yaml"]),
                commit("c2", &["crates/x/src/lib.rs", "docs/x.md"]),
            ],
            changelog_before: "## 2.4.4\n".to_owned(),
            changelog_after: "## 2.5.0\n## 2.4.4\n".to_owned(),
            version: "2.5.0".to_owned(),
        }
    );
}

#[test]
fn a_changelog_the_base_lacks_reads_as_empty() {
    let scratch = Scratch::new("no-changelog");
    let scenario = GitScenario::clean_on("feature")
        .base("develop", "b0")
        .committed_after("b0", "c1", "commit c1", &["CHANGELOG.md"])
        .shown("HEAD", "CHANGELOG.md", "## 2.4.4\n")
        .shown("HEAD", "crates/loft-cli/Cargo.toml", MANIFEST);
    let history = read(
        &simulated(&scenario, scratch.path()),
        scratch.path(),
        "develop",
    )
    .unwrap();
    assert_eq!(history.changelog_before, "");
}

#[test]
fn a_base_that_names_no_commit_or_shares_none_with_head_is_refused_by_its_name() {
    let scratch = Scratch::new("refusals");
    let scenario = GitScenario::clean_on("feature").unrelated("orphan");
    let git = simulated(&scenario, scratch.path());
    let unknown = read(&git, scratch.path(), "nosuch").unwrap_err();
    assert_eq!(unknown, BaseRefusal::UnknownBase("nosuch".to_owned()));
    assert!(unknown.to_string().contains("`nosuch`"), "{unknown}");
    let unrelated = read(&git, scratch.path(), "orphan").unwrap_err();
    assert_eq!(
        unrelated,
        BaseRefusal::NoCommonAncestor("orphan".to_owned())
    );
    assert!(unrelated.to_string().contains("`orphan`"), "{unrelated}");
}
