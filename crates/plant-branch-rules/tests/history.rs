//! The base a run checks against, and the history the check reads through git, as the git
//! simulator scripts it.

use loft_ports::git::BaseRefusal;
use plant_branch_rules::{Changelog, bases_of, read};
use software_plant::GitScenario;

use crate::fixture::{Scratch, commit, merge, simulated, with_parents};

const MANIFEST: &str =
    "[package]\nname = \"loft-cli\"\nversion = \"2.5.0\"\n\n[dependencies]\nversion = \"9\"\n";

fn bases(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn without_base_the_base_is_the_pull_request_s_branch_on_origin_and_develop_elsewhere() {
    assert_eq!(
        bases_of(None, Some("develop-2.5".to_owned())),
        bases(&["origin/develop-2.5"])
    );
    assert_eq!(
        bases_of(None, Some(String::new())),
        bases(&["develop", "origin/develop"])
    );
    assert_eq!(bases_of(None, None), bases(&["develop", "origin/develop"]));
}

#[test]
fn without_a_local_develop_the_base_is_develop_on_origin() {
    let scratch = Scratch::new("origin-develop");
    let scenario = GitScenario::clean_on("feature")
        .base("origin/develop", "b0")
        .committed_after("b0", "c1", "commit c1", &["spec/a.yaml"]);
    let git = simulated(&scenario, scratch.path());
    let commits = read(&git, scratch.path(), &bases_of(None, None)).unwrap();
    assert_eq!(
        commits,
        [with_parents(commit("c1", &["spec/a.yaml"]), &["b0"])]
    );
    assert_eq!(
        read(&git, scratch.path(), &bases(&["develop"])),
        Err(BaseRefusal::UnknownBase("develop".to_owned()))
    );
}

#[test]
fn base_names_the_base_in_place_of_the_default() {
    assert_eq!(
        bases_of(Some("main".to_owned()), Some("develop".to_owned())),
        bases(&["main"])
    );
}

#[test]
fn the_history_is_the_branch_s_commits_their_parents_their_paths_and_each_changelog_change() {
    let scratch = Scratch::new("history");
    let scenario = GitScenario::clean_on("feature")
        .base("develop", "b0")
        .committed_after("b0", "c1", "commit c1", &["spec/a.yaml"])
        .committed_after("b0", "c2", "commit c2", &["CHANGELOG.md", "docs/x.md"])
        .committed_from("b0", "m1", &["c2", "b1"], "merge m1", &[])
        .holding("c1", "CHANGELOG.md", "## 2.4.4\n")
        .holding("c2", "CHANGELOG.md", "## 2.5.0\n## 2.4.4\n")
        .holding("c2", "crates/loft-cli/Cargo.toml", MANIFEST);
    let git = simulated(&scenario, scratch.path());
    let mut changed = with_parents(commit("c2", &["CHANGELOG.md", "docs/x.md"]), &["c1"]);
    changed.changelog = Some(Changelog {
        before: "## 2.4.4\n".to_owned(),
        after: "## 2.5.0\n## 2.4.4\n".to_owned(),
        version: "2.5.0".to_owned(),
    });
    assert_eq!(
        read(&git, scratch.path(), &bases(&["develop"])).unwrap(),
        [
            with_parents(commit("c1", &["spec/a.yaml"]), &["b0"]),
            changed,
            merge("m1", &["c2", "b1"]),
        ]
    );
}

#[test]
fn a_changelog_the_first_parent_lacks_reads_as_empty() {
    let scratch = Scratch::new("no-changelog");
    let scenario = GitScenario::clean_on("feature")
        .base("develop", "b0")
        .committed_after("b0", "c1", "commit c1", &["CHANGELOG.md"])
        .holding("c1", "CHANGELOG.md", "## 2.4.4\n")
        .holding("c1", "crates/loft-cli/Cargo.toml", MANIFEST);
    let commits = read(
        &simulated(&scenario, scratch.path()),
        scratch.path(),
        &bases(&["develop"]),
    )
    .unwrap();
    assert_eq!(commits[0].changelog.as_ref().unwrap().before, "");
}

#[test]
fn a_base_that_names_no_commit_or_shares_none_with_head_is_refused_by_its_name() {
    let scratch = Scratch::new("refusals");
    let scenario = GitScenario::clean_on("feature").unrelated("orphan");
    let git = simulated(&scenario, scratch.path());
    let unknown = read(&git, scratch.path(), &bases(&["nosuch"])).unwrap_err();
    assert_eq!(unknown, BaseRefusal::UnknownBase("nosuch".to_owned()));
    assert!(unknown.to_string().contains("`nosuch`"), "{unknown}");
    let unrelated = read(&git, scratch.path(), &bases(&["orphan"])).unwrap_err();
    assert_eq!(
        unrelated,
        BaseRefusal::NoCommonAncestor("orphan".to_owned())
    );
    assert!(unrelated.to_string().contains("`orphan`"), "{unrelated}");
}
