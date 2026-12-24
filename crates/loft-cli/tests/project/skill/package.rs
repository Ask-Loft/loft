//! `loft skill package` (the `loft skill package` Feature): the maintainer's command that writes
//! every plugin package under `plugins/` from the skill sources `loft` embeds, checks them with
//! `--check`, and refuses where the repository's Codex discovery entry is broken.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::process::Output;

use serde_json::{Value, json};
use software_plant::releases::Release;
use software_plant::{Clock, Collector, ReleaseFeed};

use super::install::{CLAUDE, CODEX, installed};
use crate::common::snapshot::{copy_tree, snapshot};
use crate::common::telemetry::{asking, command, seen};
use crate::common::{EPOCH, Scratch, help, schema, skill_source, stderr, stdout};
use crate::project::plugins::PACKAGES;

/// The skill's source and its Codex discovery entry, from the repository's root.
const SOURCE: &str = "crates/loft-cli/skill/loft-spec";
const YARD: &str = "crates/loft-cli/skill/yard";
const YARD_PAGE: &str = "crates/loft-cli/skill/yard-page";
const ASSEMBLY: &str = "crates/loft-cli/skill/assembly";
const DISCOVERY: &str = ".agents/skills/loft-spec";
const LINK: &str = "../../crates/loft-cli/skill/loft-spec";

/// A plugin's root, with the host directory `loft skill install` writes its package to, if it
/// installs one, and the files of its Yard adaptation.
type Plugin = (&'static str, Option<&'static str>, &'static [&'static str]);

const PLUGINS: [Plugin; 5] = [
    ("plugins/claude/loft", Some(CLAUDE), &["agents/claude.md"]),
    ("plugins/codex/loft", Some(CODEX), &["agents/codex.md"]),
    (
        "plugins/grok-build/loft",
        None,
        &[
            "agents/grok-build.md",
            "agents/revisions.md",
            "agents/grok.md",
        ],
    ),
    (
        "plugins/grok-build-tui/loft",
        None,
        &[
            "agents/grok-build-tui.md",
            "agents/revisions.md",
            "agents/grok.md",
        ],
    ),
    (
        "plugins/github-copilot/loft",
        None,
        &["agents/github-copilot.md", "agents/revisions.md"],
    ),
];

/// The shared skill as it is: the source without any host's adaptation.
fn shared_skill() -> BTreeMap<String, Vec<u8>> {
    let mut files = snapshot(&skill_source());
    files.retain(|path, _| !path.starts_with("agents"));
    files
}

/// A directory standing for the repository of `loft`: the sources of both skills, and the
/// discovery entry linked to the `loft-spec` skill's.
fn repository() -> Scratch {
    let scratch = Scratch::empty();
    copy_tree(&skill_source(), &scratch.0.join(SOURCE));
    copy_tree(&skill_source().join("../yard"), &scratch.0.join(YARD));
    copy_tree(
        &skill_source().join("../yard-page"),
        &scratch.0.join(YARD_PAGE),
    );
    copy_tree(
        &skill_source().join("../assembly"),
        &scratch.0.join(ASSEMBLY),
    );
    fs::create_dir_all(scratch.0.join(".agents/skills")).unwrap();
    symlink(LINK, scratch.0.join(DISCOVERY)).unwrap();
    scratch
}

/// `scratch` after `loft skill package` ran there and succeeded.
fn packaged(scratch: Scratch) -> Scratch {
    let output = scratch.loft(&["skill", "package"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    scratch
}

fn json_of(output: &Output) -> Value {
    schema::conforming(&output.stdout, crate::schema_json!("skill-package"))
}

fn yard_source(path: &str) -> String {
    let source = skill_source().join("../yard").join(path);
    fs::read_to_string(source).unwrap()
}

#[test]
fn after_skill_package_runs_each_package_equals_its_composition() {
    let scratch = packaged(repository());
    let composed = installed();
    for (root, package, adaptation) in PLUGINS {
        let expected = package.map_or_else(shared_skill, |at| snapshot(&composed.0.join(at)));
        assert_eq!(
            snapshot(&scratch.0.join(root).join("skills/loft-spec")),
            expected,
            "{root}"
        );
        let yard = fs::read_to_string(scratch.0.join(root).join("skills/yard/SKILL.md")).unwrap();
        let parts = [&["SKILL.md"], adaptation].concat();
        let expected: Vec<String> = parts.into_iter().map(yard_source).collect();
        assert_eq!(yard, expected.join("\n"), "{root}");
        let mut skills: Vec<String> = fs::read_dir(scratch.0.join(root).join("skills"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        skills.sort();
        // Only Codex, which offers a plugin no command of its own, carries `yard-page`, and only
        // Claude Code, whose adapter has the tool that starts an Assembly, carries `assembly`.
        let expected: &[&str] = if package == Some(CODEX) {
            &["loft-spec", "yard", "yard-page"]
        } else if package == Some(CLAUDE) {
            &["assembly", "loft-spec", "yard"]
        } else {
            &["loft-spec", "yard"]
        };
        assert_eq!(skills, expected, "{root}");
    }
    let assembly = scratch
        .0
        .join("plugins/claude/loft/skills/assembly/SKILL.md");
    let source = skill_source().join("../assembly");
    let expected = format!(
        "{}\n{}",
        fs::read_to_string(source.join("SKILL.md")).unwrap(),
        fs::read_to_string(source.join("agents/claude.md")).unwrap()
    );
    assert_eq!(fs::read_to_string(assembly).unwrap(), expected);
    let page = scratch
        .0
        .join("plugins/codex/loft/skills/yard-page/SKILL.md");
    let source = skill_source().join("../yard-page/SKILL.md");
    assert_eq!(
        fs::read_to_string(page).unwrap(),
        fs::read_to_string(source).unwrap()
    );
}

#[test]
fn a_codex_yard_page_package_that_differs_from_its_source_is_named_by_the_check() {
    let scratch = packaged(repository());
    let changed = "plugins/codex/loft/skills/yard-page/SKILL.md";
    fs::write(scratch.0.join(changed), "edited by hand\n").unwrap();
    let output = scratch.loft(&["skill", "package", "--check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(json_of(&output)["changed"], json!([changed]));
}

#[test]
fn a_grok_build_package_file_that_differs_is_named_by_the_check_and_rewritten_from_the_source() {
    let scratch = packaged(repository());
    let before = snapshot(&scratch.0);
    let changed = "plugins/grok-build/loft/skills/yard/SKILL.md";
    let missing = "plugins/grok-build-tui/loft/skills/loft-spec/references/format.md";
    let extra = "plugins/grok-build-tui/loft/skills/yard-page/SKILL.md";
    fs::write(scratch.0.join(changed), "edited by hand\n").unwrap();
    fs::remove_file(scratch.0.join(missing)).unwrap();
    fs::create_dir_all(scratch.0.join(extra).parent().unwrap()).unwrap();
    fs::write(scratch.0.join(extra), "left behind\n").unwrap();
    let output = scratch.loft(&["skill", "package", "--check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let document = json_of(&output);
    assert_eq!(document["changed"], json!([changed]));
    assert_eq!(document["missing"], json!([missing]));
    assert_eq!(document["extra"], json!([extra]));
    assert!(snapshot(&packaged(scratch).0) == before, "a file differs");
}

#[test]
fn skill_package_reports_the_package_directories_it_wrote() {
    let scratch = repository();
    let output = scratch.loft(&["skill", "package", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let document = json_of(&output);
    assert_eq!(document["outcome"], "packaged");
    assert_eq!(document["packages"], json!(PACKAGES));
}

#[test]
fn skill_package_sends_no_command_event_and_asks_for_no_update() {
    let scratch = repository();
    seen(&scratch);
    let collector = Collector::accepting();
    let output = command(&scratch, None, &collector)
        .args(["skill", "package"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(collector.requests().len(), 0);
    let feed = ReleaseFeed::listing(vec![Release::published("v99.0.0")]);
    let mut command = scratch.command(None, &Clock::fixed(EPOCH));
    let output = asking(&mut command, &feed.url())
        .args(["skill", "package"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(feed.requests().len(), 0);
}

#[test]
fn neither_loft_help_nor_loft_skill_help_lists_skill_package() {
    assert!(help::subcommands().contains(&"skill".to_owned()));
    assert_eq!(help::skill_commands(), ["install"]);
}

#[test]
fn a_committed_package_that_equals_its_composition_checks_with_exit_0() {
    let scratch = packaged(repository());
    let before = snapshot(&scratch.0);
    let output = scratch.loft(&["skill", "package", "--check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let document = json_of(&output);
    assert_eq!(document["outcome"], "current");
    for list in ["changed", "missing", "extra"] {
        assert_eq!(document[list], json!([]), "{list}");
    }
    assert!(snapshot(&scratch.0) == before, "a file changed");
}

#[test]
fn a_changed_missing_or_extra_package_file_is_named_and_exits_1_writing_nothing() {
    let scratch = packaged(repository());
    let changed = "plugins/claude/loft/skills/yard/SKILL.md";
    let missing = "plugins/codex/loft/skills/loft-spec/references/format.md";
    let extra = "plugins/claude/loft/skills/loft-spec/references/stale.md";
    fs::write(scratch.0.join(changed), "edited by hand\n").unwrap();
    fs::remove_file(scratch.0.join(missing)).unwrap();
    fs::write(scratch.0.join(extra), "left behind\n").unwrap();
    let before = snapshot(&scratch.0);
    let output = scratch.loft(&["skill", "package", "--check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let document = json_of(&output);
    assert_eq!(document["outcome"], "drift");
    assert_eq!(document["changed"], json!([changed]));
    assert_eq!(document["missing"], json!([missing]));
    assert_eq!(document["extra"], json!([extra]));
    let output = scratch.loft(&["skill", "package", "--check"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    for path in [changed, missing, extra] {
        assert!(
            stdout(&output).contains(path),
            "{path}: {}",
            stdout(&output)
        );
    }
    assert!(snapshot(&scratch.0) == before, "a file changed");
}

/// The repository with its discovery entry broken in each way: missing, copied, and linked
/// elsewhere.
fn broken() -> [(&'static str, Scratch); 3] {
    let missing = repository();
    fs::remove_file(missing.0.join(DISCOVERY)).unwrap();
    let copied = repository();
    fs::remove_file(copied.0.join(DISCOVERY)).unwrap();
    fs::create_dir_all(copied.0.join(DISCOVERY).join("agents")).unwrap();
    for path in ["SKILL.md", "agents/openai.yaml"] {
        fs::copy(
            copied.0.join(SOURCE).join(path),
            copied.0.join(DISCOVERY).join(path),
        )
        .unwrap();
    }
    let elsewhere = repository();
    fs::remove_file(elsewhere.0.join(DISCOVERY)).unwrap();
    symlink("../../crates/loft-cli/skill", elsewhere.0.join(DISCOVERY)).unwrap();
    [
        ("missing", missing),
        ("copied", copied),
        ("elsewhere", elsewhere),
    ]
}

#[test]
fn a_broken_discovery_entry_is_refused_and_named_and_no_package_file_changes() {
    for (case, scratch) in broken() {
        let committed = scratch
            .0
            .join("plugins/claude/loft/skills/loft-spec/SKILL.md");
        fs::create_dir_all(committed.parent().unwrap()).unwrap();
        fs::write(&committed, "committed\n").unwrap();
        let before = snapshot(&scratch.0);
        for check in [&[][..], &["--check"]] {
            let output = scratch.loft(&[&["skill", "package"][..], check].concat());
            assert_eq!(output.status.code(), Some(1), "{case}: {}", stderr(&output));
            assert!(
                stderr(&output).contains(DISCOVERY),
                "{case}: {}",
                stderr(&output)
            );
            let args = [&["skill", "package", "--format", "json"][..], check].concat();
            let document = json_of(&scratch.loft(&args));
            assert_eq!(document["outcome"], "error", "{case}");
            assert_eq!(document["errors"][0]["kind"], "discovery", "{case}");
            assert!(snapshot(&scratch.0) == before, "{case}: a file changed");
        }
    }
}

/// A packaged repository whose sources differ from the ones `loft` embeds: two edited, one of
/// them the `yard-page` skill's, and one removed. Gives the three, from the repository's root.
fn stale() -> (Scratch, [String; 3]) {
    let scratch = packaged(repository());
    let edited = format!("{YARD}/agents/codex.md");
    let page = format!("{YARD_PAGE}/SKILL.md");
    let removed = format!("{SOURCE}/references/format.md");
    fs::write(scratch.0.join(&edited), "edited after the build\n").unwrap();
    fs::write(scratch.0.join(&page), "edited after the build\n").unwrap();
    fs::remove_file(scratch.0.join(&removed)).unwrap();
    (scratch, [edited, page, removed])
}

#[test]
fn a_source_that_differs_from_the_embedded_one_is_refused_and_named_and_no_package_file_changes() {
    let (scratch, sources) = stale();
    let before = snapshot(&scratch.0);
    for check in [&[][..], &["--check"]] {
        let output = scratch.loft(&[&["skill", "package"][..], check].concat());
        assert_eq!(
            output.status.code(),
            Some(1),
            "{check:?}: {}",
            stderr(&output)
        );
        for source in &sources {
            assert!(
                stderr(&output).contains(source.as_str()),
                "{check:?} {source}: {}",
                stderr(&output)
            );
        }
        let args = [&["skill", "package", "--format", "json"][..], check].concat();
        let document = json_of(&scratch.loft(&args));
        assert_eq!(document["outcome"], "error", "{check:?}");
        let kinds: Vec<&Value> = document["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|error| &error["kind"])
            .collect();
        assert_eq!(kinds, [&json!("stale"); 3], "{check:?}");
        assert!(snapshot(&scratch.0) == before, "{check:?}: a file changed");
    }
}

#[test]
fn skill_package_check_does_not_report_current_while_a_source_differs() {
    let (scratch, _) = stale();
    let output = scratch.loft(&["skill", "package", "--check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_ne!(json_of(&output)["outcome"], "current");
    let output = scratch.loft(&["skill", "package", "--check"]);
    assert!(
        !stdout(&output).contains("every package equals its composition"),
        "{}",
        stdout(&output)
    );
}
