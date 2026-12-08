//! The tools CI installs from crates.io through a script of their own are each pinned in one
//! place: the `version=` line of that script, which installs that version and refuses any other.
//! No workflow or guide names a version of its own, so raising a pin is one line, and every
//! workflow that runs a tool installs it through its script first.

use std::fs;

use crate::common::workspace;

/// Each pinned tool and its script: every script under `scripts/` that installs a crate with
/// `cargo install <tool> ... --version "$version"`, so a script added later is held as well.
fn tools() -> Vec<(String, String)> {
    let mut tools = Vec::new();
    for entry in fs::read_dir(workspace().join("scripts")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "sh") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let installed = text.lines().find_map(|line| {
            let rest = line.split("cargo install ").nth(1)?;
            line.contains("--version \"$version\"")
                .then(|| rest.split(' ').next().unwrap_or_default().to_owned())
        });
        if let Some(tool) = installed {
            let name = path.file_name().unwrap().to_string_lossy();
            tools.push((tool, format!("scripts/{name}")));
        }
    }
    tools.sort();
    assert!(tools.len() >= 2, "the scan found {tools:?}");
    tools
}

/// Whether `line` names a version: three dot-separated runs of digits, as `0.2.0`.
fn names_a_version(line: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|word| {
            let parts: Vec<&str> = word.trim_matches('.').split('.').collect();
            parts.len() == 3 && parts.iter().all(|part| !part.is_empty())
        })
}

/// The lines of `text` that name `tool` and a version.
fn pins<'a>(tool: &str, text: &'a str) -> Vec<&'a str> {
    text.lines()
        .filter(|line| line.contains(tool) && names_a_version(line))
        .collect()
}

/// The files beside the scripts that run the tools or tell how to.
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
fn each_pinned_tool_s_version_is_pinned_in_its_script_alone() {
    let readers = readers();
    assert!(readers.len() >= 5, "the scan found {} files", readers.len());
    for (tool, script) in tools() {
        let text = fs::read_to_string(workspace().join(&script)).unwrap();
        let pinned: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("version=") && names_a_version(line))
            .collect();
        assert_eq!(pinned.len(), 1, "{script} pins {pinned:?}");
        let elsewhere: Vec<String> = readers
            .iter()
            .flat_map(|(file, text)| {
                pins(&tool, text)
                    .into_iter()
                    .map(move |line| format!("{file}: {line}"))
            })
            .collect();
        assert_eq!(
            elsewhere,
            Vec::<String>::new(),
            "name {tool}'s version only in {script}, and install it with `{script} install`"
        );
    }
}

/// How often the workflow `file` runs `script`, each run checked to follow the script's install.
fn runs_after_install(file: &str, text: &str, script: &str) -> usize {
    let run = format!("- run: {script}");
    let install = format!("- run: {script} install");
    let steps: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with(&run))
        .collect();
    let runs: Vec<usize> = (0..steps.len()).filter(|&at| steps[at] == run).collect();
    for &at in &runs {
        assert!(
            at > 0 && steps[at - 1] == install,
            "{file} runs {script} without installing it through the script first"
        );
    }
    runs.len()
}

#[test]
fn a_workflow_that_runs_a_pinned_tool_installs_it_through_its_script_first() {
    let readers = readers();
    for (_, script) in tools() {
        let runs: usize = readers
            .iter()
            .filter(|(file, _)| file.starts_with(".github/workflows/"))
            .map(|(file, text)| runs_after_install(file, text, &script))
            .sum();
        assert_eq!(runs, 2, "{script} runs in CI and in the release");
    }
}

#[test]
fn a_version_is_three_runs_of_digits() {
    assert_eq!(
        pins(
            "deslop-please",
            "tool: deslop-please@0.2.0\ndeslop-please 0.10.1 ok\nscripts/deslop.sh install"
        ),
        ["tool: deslop-please@0.2.0", "deslop-please 0.10.1 ok"]
    );
    assert!(!names_a_version("deslop-please found 2 errors in 1.5 s"));
}
