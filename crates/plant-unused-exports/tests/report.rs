//! The check's report: each finding on a line of its own, in the order of the files and lines, and
//! whether the check passes.

use plant_unused_exports::{EXEMPT, findings, report};

use crate::index::{Written, function};

#[test]
fn each_finding_is_written_as_its_file_its_line_and_its_name_in_the_order_of_the_files_and_lines() {
    let written = Written::default()
        .define("crates/yardlog/src/b.rs", 9, &function("yardlog", "late"))
        .define("crates/yardlog/src/b.rs", 2, &function("yardlog", "early"))
        .define("crates/yardlog/src/a.rs", 30, &function("yardlog", "first"));
    let mut out = Vec::new();
    let passed = report(&findings(&written.index(), EXEMPT), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "crates/yardlog/src/a.rs:30: first",
            "crates/yardlog/src/b.rs:2: early",
            "crates/yardlog/src/b.rs:9: late",
        ]
    );
    assert!(!passed);
}

#[test]
fn the_check_fails_while_it_reports_a_finding_and_passes_when_it_reports_none() {
    let mut out = Vec::new();
    assert!(report(&[], &mut out).unwrap());
    let unused =
        Written::default().define("crates/yardlog/src/a.rs", 1, &function("yardlog", "lone"));
    assert!(!report(&findings(&unused.index(), EXEMPT), &mut out).unwrap());
}
