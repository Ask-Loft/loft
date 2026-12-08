//! The workspace's tests fall into the groups `in-process` and `process`, each a nextest profile,
//! and `--group` runs only one of them; the in-process group's tests start no process.

use std::fs;
use std::path::Path;

use software_plant::GitScenario;

use crate::fixture::{Fixture, passing};
use crate::workspace::root;

/// The crates whose tests make up the in-process group.
const IN_PROCESS: &[&str] = &["loftspec", "yardlog", "loft-common"];

/// What a test source must not name, outside a string, for its tests to start no process.
const STARTS: &[&str] = &[
    "Command::new",
    "process::Command",
    "software_plant",
    "real_git",
];

/// The `default-filter` of the nextest profile `name`.
fn default_filter(name: &str) -> String {
    let config = fs::read_to_string(root().join(".config/nextest.toml")).unwrap();
    let header = format!("[profile.{name}]");
    config
        .lines()
        .skip_while(|line| line.trim() != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.trim().strip_prefix("default-filter = "))
        .map_or_else(
            || panic!("the profile `{name}` has no default-filter"),
            |filter| filter.trim_matches('\'').to_owned(),
        )
}

/// The test step's command of a dry run with `args`.
fn test_step(name: &str, args: &[&str]) -> String {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", "1f2e3d4c5b6a79881f2e3d4c5b6a79881f2e3d4c")
        .changed_since("develop", &["crates/yardlog/src/lib.rs"]);
    let fixture = Fixture::new(name, &scenario, &passing()).with_crates(&["yardlog"]);
    let output = fixture.run_at_top(args);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("cargo nextest"))
        .expect("the test step runs")
        .to_owned()
}

#[test]
fn the_in_process_group_holds_the_tests_of_loftspec_yardlog_and_loft_common() {
    let terms: Vec<String> = IN_PROCESS
        .iter()
        .map(|name| format!("package({name})"))
        .collect();
    assert_eq!(default_filter("in-process"), terms.join(" | "));
}

#[test]
fn the_process_group_holds_each_test_that_the_in_process_group_does_not_hold() {
    assert_eq!(
        default_filter("process"),
        format!("not ({})", default_filter("in-process"))
    );
}

#[test]
fn group_in_process_runs_only_the_tests_of_the_in_process_group() {
    assert_eq!(
        test_step("group-in", &["--group", "in-process", "--dry-run"]),
        "cargo nextest run --workspace --profile in-process"
    );
}

#[test]
fn group_process_runs_only_the_tests_of_the_process_group() {
    assert_eq!(
        test_step("group-process", &["--group", "process", "--dry-run"]),
        "cargo nextest run --workspace --profile process"
    );
}

#[test]
fn with_focused_group_runs_only_the_tests_that_both_select() {
    assert_eq!(
        test_step(
            "group-focused",
            &["--focused", "--group", "in-process", "--dry-run"]
        ),
        "cargo nextest run --workspace --profile in-process -E 'rdeps(yardlog)'"
    );
}

#[test]
fn a_group_other_than_in_process_and_process_is_a_usage_error_that_names_the_group() {
    let fixture = Fixture::new(
        "group-unknown",
        &GitScenario::clean_on("feature"),
        &passing(),
    );
    let output = fixture.run_at_top(&["--group", "fast"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("fast"), "{stderr}");
    assert_eq!(fixture.tools.calls(), Vec::new());
}

/// `text` with the content of each string literal left out.
fn without_strings(text: &str) -> String {
    text.split('"').step_by(2).collect::<Vec<_>>().join("\"\"")
}

/// The Rust sources under `dir` that hold tests, at any depth.
fn test_sources(dir: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            test_sources(&path, found);
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_default();
        let in_tests = path.components().any(|part| part.as_os_str() == "tests");
        if path.extension().is_some_and(|ext| ext == "rs") && (in_tests || text.contains("#[test]"))
        {
            found.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn no_test_source_of_the_in_process_group_starts_a_process() {
    let mut sources = Vec::new();
    for name in IN_PROCESS {
        let dir = root().join("crates").join(name);
        test_sources(&dir.join("tests"), &mut sources);
        test_sources(&dir.join("src"), &mut sources);
    }
    assert!(sources.len() > 50, "the sources are found");
    for (path, text) in sources {
        let code = without_strings(&text);
        for start in STARTS {
            assert!(!code.contains(start), "{path} names `{start}`");
        }
    }
}
