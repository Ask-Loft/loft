//! deslop-please, the architecture check, is pinned in one place: the `version=` line of
//! `scripts/deslop.sh`, which installs that version from crates.io and refuses any other. No
//! workflow or guide names a version of its own, so raising the pin is one line, and every
//! workflow that runs the check installs it through the script first.

use std::fs;

use crate::common::workspace;

const SCRIPT: &str = "scripts/deslop.sh";

/// Whether `line` names a version: three dot-separated runs of digits, as `0.2.0`.
fn names_a_version(line: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|word| {
            let parts: Vec<&str> = word.trim_matches('.').split('.').collect();
            parts.len() == 3 && parts.iter().all(|part| !part.is_empty())
        })
}

/// The lines of `text` that name deslop-please and a version.
fn pins(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.contains("deslop-please") && names_a_version(line))
        .collect()
}

/// The files beside the script that run deslop-please or tell how to.
fn readers() -> Vec<(String, String)> {
    let root = workspace();
    let mut files = vec!["AGENTS.md".to_owned(), "CONTRIBUTING.md".to_owned()];
    for entry in fs::read_dir(root.join(".github/workflows")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        files.push(format!(".github/workflows/{name}"));
    }
    files
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(root.join(&file)).unwrap();
            (file, text)
        })
        .collect()
}

#[test]
fn deslop_please_s_version_is_pinned_in_its_script_alone() {
    let script = fs::read_to_string(workspace().join(SCRIPT)).unwrap();
    let pinned: Vec<&str> = script
        .lines()
        .filter(|line| line.starts_with("version=") && names_a_version(line))
        .collect();
    assert_eq!(pinned.len(), 1, "{SCRIPT} pins {pinned:?}");
    let readers = readers();
    assert!(readers.len() >= 5, "the scan found {} files", readers.len());
    let elsewhere: Vec<String> = readers
        .iter()
        .flat_map(|(file, text)| {
            pins(text)
                .into_iter()
                .map(move |line| format!("{file}: {line}"))
        })
        .collect();
    assert_eq!(
        elsewhere,
        Vec::<String>::new(),
        "name deslop-please's version only in {SCRIPT}, and install it with `{SCRIPT} install`"
    );
}

#[test]
fn a_workflow_that_runs_the_architecture_check_installs_it_through_the_script_first() {
    let mut runs = 0;
    for (file, text) in readers()
        .iter()
        .filter(|(file, _)| file.starts_with(".github/workflows/"))
    {
        let steps: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("- run: scripts/deslop.sh"))
            .collect();
        for (at, step) in steps.iter().enumerate() {
            if *step == "- run: scripts/deslop.sh" {
                runs += 1;
                assert!(
                    at > 0 && steps[at - 1] == "- run: scripts/deslop.sh install",
                    "{file} runs the check without installing it through {SCRIPT} first"
                );
            }
        }
    }
    assert_eq!(runs, 2, "the check runs in CI and in the release");
}

#[test]
fn a_version_is_three_runs_of_digits() {
    assert_eq!(
        pins("tool: deslop-please@0.2.0\ndeslop-please 0.10.1 ok\nscripts/deslop.sh install"),
        ["tool: deslop-please@0.2.0", "deslop-please 0.10.1 ok"]
    );
    assert!(!names_a_version("deslop-please found 2 errors in 1.5 s"));
}
