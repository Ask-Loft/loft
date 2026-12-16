//! The workspace's tests fall into the groups `in-process` and `process`, each a nextest profile,
//! and `--group` runs only one of them; the in-process group's tests start no process.

use std::fs;

use software_plant::GitScenario;

use plant_quality_gate::Group;
use plant_quality_gate::plan::plan;

use crate::fixture::{BASE, Fixture, Workspace, passing};
use crate::workspace::{root, test_sources};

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

/// The test step's command among `commands`.
fn test_step(commands: Vec<String>) -> String {
    commands
        .into_iter()
        .find(|line| line.starts_with("cargo nextest"))
        .expect("the test step runs")
}

/// The commands a dry run of the gate's binary with `args` prints, in a repository whose branch
/// changed `crates/yardlog/src/lib.rs`.
fn dry_run(name: &str, args: &[&str]) -> Vec<String> {
    let scenario = GitScenario::clean_on("feature")
        .base("develop", BASE)
        .changed_since("develop", &["crates/yardlog/src/lib.rs"]);
    let fixture = Fixture::new(name, &scenario, &passing()).with_crates(&["yardlog"]);
    let output = fixture.run_at_top(&[args, &["--dry-run"]].concat());
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The test step's command of a full run of the tests of `group`.
fn full(name: &str, group: Group) -> String {
    let workspace = Workspace::new(name, &["yardlog"]);
    test_step(plan(workspace.root(), None, Some(group)).commands())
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
        test_step(dry_run("group-in", &["--group", "in-process"])),
        "cargo nextest run --workspace --profile in-process"
    );
}

#[test]
fn group_process_runs_only_the_tests_of_the_process_group() {
    assert_eq!(
        full("group-process", Group::Process),
        "cargo nextest run --workspace --profile process"
    );
}

#[test]
fn with_focused_group_runs_only_the_tests_that_both_select() {
    assert_eq!(
        test_step(dry_run(
            "group-focused",
            &["--focused", "--group", "in-process"]
        )),
        "cargo nextest run --workspace --profile in-process --no-tests=pass -E 'rdeps(yardlog) | package(loft-cli) | package(plant-quality-gate) | package(software-plant)'"
    );
}

#[test]
fn with_focused_a_group_that_holds_none_of_the_tests_the_focus_selects_passes_its_test_step() {
    let step = test_step(dry_run(
        "group-focused-none",
        &["--focused", "--group", "in-process"],
    ));
    assert!(step.contains(" --no-tests=pass "), "{step}");
    let full = full("group-full-none", Group::InProcess);
    assert!(!full.contains("--no-tests"), "{full}");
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

#[test]
fn no_test_source_of_the_in_process_group_starts_a_process() {
    let sources: Vec<_> = IN_PROCESS
        .iter()
        .flat_map(|name| test_sources(&root().join("crates").join(name)))
        .collect();
    assert!(sources.len() > 50, "the sources are found");
    for (path, text) in sources {
        let code = without_strings(&text);
        for start in STARTS {
            assert!(!code.contains(start), "{} names `{start}`", path.display());
        }
    }
}
