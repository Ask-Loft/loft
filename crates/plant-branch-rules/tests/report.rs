//! How the branch check writes its findings, and what its report says of the run.

use plant_branch_rules::{findings, report};

use crate::fixture::{commit, history};

#[test]
fn a_finding_about_a_commit_names_its_short_id_its_subject_and_the_rule_it_breaks() {
    let branch = history(vec![
        commit("0123456789abcdef", &["crates/x/src/lib.rs"]),
        commit("fedcba9876543210", &["spec/a.yaml", "crates/x/src/lib.rs"]),
    ]);
    let mut out = Vec::new();
    report(&findings(&branch), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "01234567 commit 0123456789abcdef: changes code before the branch's first change of \
         `spec/`, fedcba98; commit the specification first"
    );
    assert_eq!(
        lines[1],
        "fedcba98 commit fedcba9876543210: changes `spec/` and `crates/x/src/lib.rs`; commit the \
         specification alone"
    );
    assert_eq!(
        lines[2],
        "branch-rules: 2 findings; rewrite the branch's commits before it merges"
    );
}

#[test]
fn a_finding_names_at_most_three_paths_and_counts_the_rest() {
    let branch = history(vec![commit(
        "aaaa0001",
        &["spec/a.yaml", "a.txt", "b.txt", "c.txt", "d.txt", "e.txt"],
    )]);
    let found = findings(&branch);
    assert!(
        found[0]
            .rule
            .starts_with("changes `spec/` and `a.txt`, `b.txt`, `c.txt`, 2 more;"),
        "{}",
        found[0].rule
    );
}

#[test]
fn the_report_says_whether_the_branch_keeps_every_rule() {
    let mut out = Vec::new();
    assert!(report(&[], &mut out).unwrap());
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "branch-rules: the branch keeps the rules of the history\n"
    );
    let broken = findings(&history(vec![commit(
        "aaaa0001",
        &["spec/a.yaml", "x.txt"],
    )]));
    assert!(!report(&broken, &mut Vec::new()).unwrap());
}
