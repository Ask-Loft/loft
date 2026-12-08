//! The rules of the history over histories the tests write: a change of the specification is
//! committed alone and before the branch's first change of code, and only the version the
//! branch sets gains an entry in `CHANGELOG.md`.

use plant_branch_rules::{History, findings};

use crate::fixture::{commit, history};

/// Where each finding of `history` lies.
fn found(history: &History) -> Vec<String> {
    findings(history)
        .into_iter()
        .map(|finding| finding.at)
        .collect()
}

#[test]
fn a_commit_that_changes_spec_and_a_path_outside_it_is_reported() {
    let branch = history(vec![
        commit("aaaa0001", &["spec/a.yaml", "crates/x/src/lib.rs"]),
        commit("aaaa0002", &["spec/b.yaml", "docs/guide.md"]),
    ]);
    assert_eq!(
        found(&branch),
        ["aaaa0001 commit aaaa0001", "aaaa0002 commit aaaa0002"]
    );
}

#[test]
fn a_commit_that_changes_only_spec_the_trace_and_the_lock_is_not_reported() {
    let branch = history(vec![
        commit(
            "aaaa0001",
            &["spec/a.yaml", "loft.trace.yaml", "loft.lock.json"],
        ),
        commit("aaaa0002", &["crates/x/src/lib.rs", "loft.trace.yaml"]),
    ]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_commit_that_changes_a_v1_output_and_a_path_that_is_not_one_is_reported() {
    let branch = history(vec![
        commit(
            "aaaa0001",
            &[
                "testdata/v1/reading-list/v1-lint.json",
                "crates/x/src/lib.rs",
            ],
        ),
        commit(
            "aaaa0002",
            &[
                "testdata/v1/d11/v1-ears.json",
                "testdata/v1/divergences.json",
            ],
        ),
    ]);
    assert_eq!(
        found(&branch),
        ["aaaa0001 commit aaaa0001", "aaaa0002 commit aaaa0002"]
    );
}

#[test]
fn a_commit_that_changes_only_v1_outputs_and_their_record_is_not_reported() {
    let branch = history(vec![commit(
        "aaaa0001",
        &[
            "testdata/v1/reading-list/v1-lint.json",
            "testdata/v1/reading-list/v1-ears.json",
            "testdata/v1/outputs.sha256",
        ],
    )]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_path_under_crates_plugins_npm_scripts_or_schemas_and_the_root_manifests_are_code() {
    for code in [
        "crates/x/src/lib.rs",
        "plugins/claude/loft/hooks/loft.ts",
        "npm/loft/index.js",
        "scripts/gate.sh",
        "schemas/check.json",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
    ] {
        let branch = history(vec![
            commit("aaaa0001", &[code]),
            commit("aaaa0002", &["spec/a.yaml"]),
        ]);
        assert_eq!(found(&branch), ["aaaa0001 commit aaaa0001"], "{code}");
    }
    let docs_first = history(vec![
        commit("aaaa0001", &["docs/guide.md", "changes/x.md", "AGENTS.md"]),
        commit("aaaa0002", &["spec/a.yaml"]),
    ]);
    assert_eq!(found(&docs_first), Vec::<String>::new());
}

#[test]
fn the_first_commit_that_changes_code_before_the_first_that_changes_spec_is_reported() {
    let branch = history(vec![
        commit("aaaa0001", &["docs/guide.md"]),
        commit("aaaa0002", &["crates/x/src/lib.rs"]),
        commit("aaaa0003", &["crates/x/src/other.rs"]),
        commit("aaaa0004", &["spec/a.yaml"]),
    ]);
    assert_eq!(found(&branch), ["aaaa0002 commit aaaa0002"]);
}

#[test]
fn a_commit_that_changes_spec_after_the_branch_s_first_may_follow_code() {
    let branch = history(vec![
        commit("aaaa0001", &["spec/a.yaml"]),
        commit("aaaa0002", &["crates/x/src/lib.rs"]),
        commit("aaaa0003", &["spec/b.yaml"]),
        commit("aaaa0004", &["crates/x/src/other.rs"]),
    ]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_branch_that_changes_code_and_not_spec_is_not_reported_for_its_order() {
    let branch = history(vec![commit("aaaa0001", &["crates/x/src/lib.rs"])]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_branch_that_changes_spec_and_no_code_is_not_reported_for_its_order() {
    let branch = history(vec![
        commit("aaaa0001", &["docs/guide.md"]),
        commit("aaaa0002", &["spec/a.yaml"]),
    ]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_heading_the_branch_adds_to_the_changelog_for_a_version_it_does_not_set_is_reported() {
    let mut branch = history(vec![commit("aaaa0001", &["CHANGELOG.md"])]);
    branch.changelog_after =
        "# Changelog\n\n## 3.0.0 (2026-12-08)\n\n- new\n\n## 2.4.4 (2026-12-01)\n".to_owned();
    let found = findings(&branch);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].at, "CHANGELOG.md");
    assert!(
        found[0].rule.contains("## 3.0.0 (2026-12-08)"),
        "{}",
        found[0].rule
    );
    assert!(
        found[0].rule.contains("`loft` is 2.4.4"),
        "{}",
        found[0].rule
    );
}

#[test]
fn a_new_heading_that_names_the_version_the_branch_sets_is_not_reported() {
    let mut branch = history(vec![commit("aaaa0001", &["CHANGELOG.md"])]);
    branch.version = "3.0.0-alpha.1".to_owned();
    branch.changelog_after =
        "# Changelog\n\n## 3.0.0-alpha.1 (2026-12-08)\n\n## 2.4.4 (2026-12-01)\n".to_owned();
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_change_to_an_entry_whose_heading_the_base_holds_is_not_reported() {
    let mut branch = history(vec![commit("aaaa0001", &["CHANGELOG.md"])]);
    branch.version = "2.5.0".to_owned();
    branch.changelog_after =
        "# Changelog\n\n## 2.4.4 (2026-12-01)\n\n### Added\n\n- rewritten by kind\n".to_owned();
    assert_eq!(found(&branch), Vec::<String>::new());
}
