//! A focused run selects the tests of each crate that a changed path reaches, and runs a step
//! that names trigger paths only when a changed path lies under one of them.

use std::collections::BTreeSet;
use std::fs;

use plant_quality_gate::Group;
use plant_quality_gate::plan::plan;

use crate::fixture::{Workspace, is_test_step};

const CRATES: &[&str] = &[
    "loft-cli",
    "loftspec",
    "loftspec-store",
    "yardlog",
    "plant-quality-gate",
];

/// The commands the gate plans for a focused run after `paths` changed, and its notes.
fn focused(name: &str, paths: &[&str]) -> (Vec<String>, String) {
    Workspace::new(name, CRATES).focused(paths)
}

/// The test step's command among `commands`, if the run makes it.
fn tests(commands: &[String]) -> Option<&str> {
    commands
        .iter()
        .map(String::as_str)
        .find(|command| is_test_step(command))
}

#[test]
fn a_changed_path_under_a_crate_selects_the_crate_and_each_crate_that_depends_on_it() {
    let (commands, _) = focused("crate", &["crates/yardlog/src/lib.rs"]);
    assert_eq!(
        tests(&commands),
        Some(
            "cargo nextest run --workspace -E 'rdeps(yardlog) | package(loft-cli) | package(plant-quality-gate)'"
        )
    );
}

#[test]
fn a_changed_path_that_only_loft_cli_s_tests_read_selects_the_tests_of_loft_cli() {
    let (commands, _) = focused(
        "loft-cli-only",
        &[
            "README.md",
            "changes/a-change.md",
            "docs/commands.md",
            "plugins/claude/loft/hooks/register.tsx",
            "schemas/check.json",
            "scripts/deslop.sh",
        ],
    );
    assert_eq!(
        tests(&commands),
        Some("cargo nextest run --workspace -E 'package(loft-cli)'")
    );
}

#[test]
fn a_changed_path_that_a_test_source_of_another_crate_reads_also_selects_that_crate() {
    let (github, _) = focused("readers-github", &[".github/workflows/ci.yml"]);
    assert_eq!(
        tests(&github),
        Some(
            "cargo nextest run --workspace -E 'package(loft-cli) | package(loftspec) | package(plant-quality-gate)'"
        )
    );
    let (contract, _) = focused("readers-crate", &["crates/loft-cli/tests/main.rs"]);
    assert_eq!(
        tests(&contract),
        Some(
            "cargo nextest run --workspace -E 'rdeps(loft-cli) | package(loftspec-store) | package(plant-quality-gate)'"
        )
    );
}

#[test]
fn any_other_changed_path_selects_every_test_of_the_workspace() {
    for (name, path) in [
        ("other-spec", "spec/loftspec.yaml"),
        ("other-lock", "Cargo.lock"),
        ("other-testdata", "testdata/golden/README.md"),
        ("other-unknown-crate", "crates/gone/src/lib.rs"),
    ] {
        let (commands, _) = focused(name, &["crates/yardlog/src/lib.rs", path]);
        assert_eq!(
            tests(&commands),
            Some("cargo nextest run --workspace"),
            "{path}"
        );
    }
}

#[test]
fn a_changed_path_in_a_crate_that_the_workspace_does_not_list_selects_every_test() {
    let workspace = Workspace::new("non-member", CRATES);
    let outside = workspace.root().join("crates/outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(
        outside.join("Cargo.toml"),
        "[package]\nname = \"outside\"\n",
    )
    .unwrap();
    let (commands, _) = workspace.focused(&["crates/outside/src/lib.rs"]);
    assert_eq!(tests(&commands), Some("cargo nextest run --workspace"));
}

#[test]
fn with_no_changed_path_the_test_step_does_not_run_and_the_gate_says_so() {
    let (commands, stderr) = focused("unchanged", &[]);
    assert_eq!(tests(&commands), None);
    assert!(
        stderr.contains("no changed path, so the step that runs the tests does not run"),
        "{stderr}"
    );
}

#[test]
fn the_page_steps_run_in_a_focused_run_only_when_a_changed_path_lies_under_the_page() {
    let page = |commands: &[String]| {
        commands
            .iter()
            .filter(|command| command.contains("npm"))
            .count()
    };
    let (untouched, stderr) = focused("page-untouched", &["crates/yardlog/src/lib.rs"]);
    assert_eq!(page(&untouched), 0);
    assert!(stderr.contains("page-tests left out"), "{stderr}");
    let (page_code, _) = focused("page-code", &["crates/loft-cli/yard-page/app.js"]);
    let (page_tests, _) = focused(
        "page-tests",
        &["crates/loft-cli/yard-page-tests/unit/a.test.js"],
    );
    assert_eq!((page(&page_code), page(&page_tests)), (2, 2));
}

#[test]
fn the_plugin_steps_run_in_a_focused_run_only_when_a_changed_path_lies_under_the_plugin() {
    let plugin = |commands: &[String]| {
        commands
            .iter()
            .filter(|command| command.starts_with("claude"))
            .count()
    };
    let (untouched, _) = focused("plugin-untouched", &["docs/commands.md"]);
    let (touched, _) = focused("plugin-touched", &["plugins/claude/loft/loft.ts"]);
    assert_eq!((plugin(&untouched), plugin(&touched)), (0, 2));
}

#[test]
fn the_unused_exports_and_docs_steps_run_in_a_focused_run_only_when_the_rust_code_changed() {
    for (step, command) in [
        ("exports", "cargo run -q -p plant-unused-exports"),
        ("docs", "cargo doc"),
    ] {
        let runs = |name: &str, paths: &[&str]| {
            focused(&format!("{step}-{name}"), paths)
                .0
                .iter()
                .any(|run| run.starts_with(command))
        };
        assert!(
            !runs("docs", &["docs/commands.md", "spec/loftspec.yaml"]),
            "{step}"
        );
        for (name, path) in [
            ("crates", "crates/yardlog/src/lib.rs"),
            ("manifest", "Cargo.toml"),
            ("lock", "Cargo.lock"),
            ("toolchain", "rust-toolchain.toml"),
        ] {
            assert!(runs(name, &[path]), "{step}: {path}");
        }
    }
}

#[test]
fn the_unused_exports_contract_step_runs_in_a_focused_run_only_when_its_crates_or_the_build_changed()
 {
    let runs = |name: &str, paths: &[&str]| {
        focused(&format!("contract-{name}"), paths)
            .0
            .iter()
            .any(|run| run.contains("--profile unused-exports-contract"))
    };
    assert!(!runs("docs", &["docs/commands.md", "spec/loftspec.yaml"]));
    assert!(!runs("other", &["crates/yardlog/src/lib.rs"]));
    for (name, path) in [
        ("check", "crates/plant-unused-exports/src/analyzer.rs"),
        ("plant", "crates/software-plant/src/analyzer.rs"),
        ("manifest", "Cargo.toml"),
        ("lock", "Cargo.lock"),
        ("toolchain", "rust-toolchain.toml"),
        ("profile", ".config/nextest.toml"),
    ] {
        assert!(runs(name, &[path]), "{path}");
    }
}

#[test]
fn a_changed_manifest_selects_the_plant_s_publication_guard_and_a_changed_source_does_not() {
    let (manifest, _) = focused("reader-manifest", &["crates/yardlog/Cargo.toml"]);
    assert!(
        tests(&manifest).is_some_and(|step| step.contains("package(software-plant)")),
        "{manifest:?}"
    );
    let (source, _) = focused("reader-source", &["crates/yardlog/src/lib.rs"]);
    assert!(
        tests(&source).is_some_and(|step| !step.contains("software-plant")),
        "{source:?}"
    );
}

#[test]
fn with_focused_a_group_that_holds_none_of_the_tests_the_focus_selects_passes_its_test_step() {
    let workspace = Workspace::new("group-focused-none", CRATES);
    // `--focused --group in-process` after a change to the README, which only loft-cli's tests
    // read: the in-process group holds none of them.
    let changed = BTreeSet::from(["README.md".to_owned()]);
    let focused = plan(workspace.root(), Some(&changed), Some(Group::InProcess)).commands();
    assert_eq!(
        tests(&focused),
        Some(
            "cargo nextest run --workspace --profile in-process --no-tests=pass -E 'package(loft-cli)'"
        )
    );
    let full = plan(workspace.root(), None, Some(Group::InProcess)).commands();
    assert_eq!(
        tests(&full),
        Some("cargo nextest run --workspace --profile in-process")
    );
}
