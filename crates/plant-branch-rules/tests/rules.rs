//! The rules of the history over histories the tests write: a change of the specification is
//! committed alone and, on each branch the history brings, before the branch's first change of
//! code; and a commit adds to `CHANGELOG.md` only the entry of the version `loft` has at it.

use plant_branch_rules::{Commit, findings};

use crate::fixture::{CHANGELOG, commit, entry, line, merge, with_parents};

/// Where each finding of `commits` lies.
fn found(commits: &[Commit]) -> Vec<String> {
    findings(commits)
        .into_iter()
        .map(|finding| finding.at)
        .collect()
}

#[test]
fn a_commit_that_changes_spec_and_a_path_outside_it_is_reported() {
    let branch = line(vec![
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
    let branch = line(vec![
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
    let branch = line(vec![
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
    let branch = line(vec![commit(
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
        let branch = line(vec![
            commit("aaaa0001", &[code]),
            commit("aaaa0002", &["spec/a.yaml"]),
        ]);
        assert_eq!(found(&branch), ["aaaa0001 commit aaaa0001"], "{code}");
    }
    let docs_first = line(vec![
        commit("aaaa0001", &["docs/guide.md", "changes/x.md", "AGENTS.md"]),
        commit("aaaa0002", &["spec/a.yaml"]),
    ]);
    assert_eq!(found(&docs_first), Vec::<String>::new());
}

#[test]
fn the_first_commit_that_changes_code_before_the_first_that_changes_spec_is_reported() {
    let branch = line(vec![
        commit("aaaa0001", &["docs/guide.md"]),
        commit("aaaa0002", &["crates/x/src/lib.rs"]),
        commit("aaaa0003", &["crates/x/src/other.rs"]),
        commit("aaaa0004", &["spec/a.yaml"]),
    ]);
    assert_eq!(found(&branch), ["aaaa0002 commit aaaa0002"]);
}

#[test]
fn a_commit_that_changes_spec_after_the_branch_s_first_may_follow_code() {
    let branch = line(vec![
        commit("aaaa0001", &["spec/a.yaml"]),
        commit("aaaa0002", &["crates/x/src/lib.rs"]),
        commit("aaaa0003", &["spec/b.yaml"]),
        commit("aaaa0004", &["crates/x/src/other.rs"]),
    ]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_branch_that_changes_code_and_not_spec_is_not_reported_for_its_order() {
    let branch = line(vec![commit("aaaa0001", &["crates/x/src/lib.rs"])]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_branch_that_changes_spec_and_no_code_is_not_reported_for_its_order() {
    let branch = line(vec![
        commit("aaaa0001", &["docs/guide.md"]),
        commit("aaaa0002", &["spec/a.yaml"]),
    ]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

/// `CHANGELOG.md` with an entry for 3.0.0 above that of 2.4.4.
const WITH_3_0_0: &str = "# Changelog\n\n## 3.0.0 (2026-12-08)\n\n- new\n\n## 2.4.4 (2026-12-01)\n";

#[test]
fn a_heading_a_commit_adds_to_the_changelog_for_a_version_loft_does_not_have_at_it_is_reported() {
    let branch = line(vec![entry("aaaa0001", WITH_3_0_0, "2.4.4")]);
    let found = findings(&branch);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].at, "aaaa0001 commit aaaa0001");
    assert!(
        found[0].rule.contains("## 3.0.0 (2026-12-08)"),
        "{}",
        found[0].rule
    );
    assert!(
        found[0].rule.contains("at the commit, 2.4.4"),
        "{}",
        found[0].rule
    );
}

#[test]
fn a_new_heading_that_names_loft_s_version_at_the_commit_that_adds_it_is_not_reported() {
    let branch = line(vec![
        entry("aaaa0001", WITH_3_0_0, "3.0.0"),
        commit("aaaa0002", &["crates/loft-cli/Cargo.toml"]),
    ]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_change_to_an_entry_whose_heading_the_first_parent_holds_is_not_reported() {
    let rewritten = format!("{CHANGELOG}\n### Added\n\n- rewritten by kind\n");
    let branch = line(vec![entry("aaaa0001", &rewritten, "2.5.0")]);
    assert_eq!(found(&branch), Vec::<String>::new());
}

#[test]
fn a_heading_a_merged_branch_added_for_its_own_version_is_not_reported() {
    let integration = vec![
        with_parents(entry("aaaa0001", WITH_3_0_0, "3.0.0"), &["b0"]),
        with_parents(commit("aaaa0002", &["docs/guide.md"]), &["b0"]),
        merge("aaaa0003", &["aaaa0002", "aaaa0001"]),
    ];
    assert_eq!(found(&integration), Vec::<String>::new());
}

#[test]
fn a_merged_branch_that_changes_code_before_its_own_spec_is_reported_whatever_the_line_did() {
    let history = vec![
        with_parents(commit("aaaa0001", &["spec/a.yaml"]), &["b0"]),
        with_parents(commit("aaaa0002", &["crates/x/src/lib.rs"]), &["b0"]),
        with_parents(commit("aaaa0003", &["spec/b.yaml"]), &["aaaa0002"]),
        merge("aaaa0004", &["aaaa0001", "aaaa0003"]),
    ];
    assert_eq!(found(&history), ["aaaa0002 commit aaaa0002"]);
}

#[test]
fn a_merged_branch_with_code_and_no_spec_is_not_held_to_the_line_s_spec() {
    let history = vec![
        with_parents(commit("aaaa0001", &["crates/x/src/lib.rs"]), &["b0"]),
        with_parents(commit("aaaa0002", &["spec/a.yaml"]), &["b0"]),
        merge("aaaa0003", &["aaaa0002", "aaaa0001"]),
    ];
    assert_eq!(found(&history), Vec::<String>::new());
}

#[test]
fn a_branch_cut_from_one_that_merged_before_it_begins_where_that_one_ends() {
    let history = vec![
        with_parents(commit("aaaa0001", &["spec/a.yaml"]), &["b0"]),
        with_parents(commit("aaaa0002", &["crates/x/src/lib.rs"]), &["aaaa0001"]),
        merge("aaaa0003", &["b0", "aaaa0002"]),
        with_parents(commit("aaaa0004", &["crates/y/src/lib.rs"]), &["aaaa0002"]),
        with_parents(commit("aaaa0005", &["spec/b.yaml"]), &["aaaa0004"]),
        merge("aaaa0006", &["aaaa0003", "aaaa0005"]),
    ];
    assert_eq!(found(&history), ["aaaa0004 commit aaaa0004"]);
}

#[test]
fn a_branch_cut_from_one_that_an_earlier_merge_brought_through_another_begins_where_that_one_ends()
{
    let history = vec![
        with_parents(commit("aaaa0001", &["spec/a.yaml"]), &["b0"]),
        with_parents(commit("aaaa0002", &["crates/x/src/lib.rs"]), &["aaaa0001"]),
        with_parents(commit("aaaa0003", &["docs/i.md"]), &["b0"]),
        merge("aaaa0004", &["aaaa0003", "aaaa0002"]),
        merge("aaaa0005", &["b0", "aaaa0004"]),
        with_parents(commit("aaaa0006", &["crates/y/src/lib.rs"]), &["aaaa0002"]),
        with_parents(commit("aaaa0007", &["spec/b.yaml"]), &["aaaa0006"]),
        merge("aaaa0008", &["aaaa0005", "aaaa0007"]),
    ];
    assert_eq!(found(&history), ["aaaa0006 commit aaaa0006"]);
}
