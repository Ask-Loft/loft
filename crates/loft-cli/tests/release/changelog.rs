//! The changelog script, `scripts/changelog.sh`, run over a scratch tree that stands for this
//! repository: a changelog and the change files under `changes/`. It writes a release's entry
//! from the change files and removes them, or refuses and changes nothing.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use loftspec::change::publish::PublishedAt;

use crate::common::{Scratch, stderr, stdout, workspace};

const SCRIPT: &str = "scripts/changelog.sh";

const CHANGELOG: &str = "# Changelog\n\nIntro.\n\n## 1.0.0 (2026-01-01)\n\n- **Old.**\n";

/// A scratch tree holding the script, the changelog `changelog` and, under `changes/`, its
/// `README.md` and each change file of `files` by its name and text.
fn tree(changelog: &str, files: &[(&str, &str)]) -> Scratch {
    let scratch = Scratch::empty();
    let root = &scratch.0;
    fs::create_dir_all(root.join("scripts")).unwrap();
    fs::create_dir_all(root.join("changes")).unwrap();
    fs::copy(workspace().join(SCRIPT), root.join(SCRIPT)).unwrap();
    fs::write(root.join("CHANGELOG.md"), changelog).unwrap();
    fs::write(root.join("changes/README.md"), "The format.\n").unwrap();
    for (name, text) in files {
        fs::write(root.join("changes").join(name), text).unwrap();
    }
    scratch
}

/// A change file of `kind` holding `body`.
fn change(kind: &str, body: &str) -> String {
    format!("---\nkind: {kind}\n---\n{body}")
}

/// The script run with `args` from the copy under `root`, which works from its own tree.
fn run(root: &Path, args: &[&str]) -> Output {
    Command::new("sh")
        .arg(root.join(SCRIPT))
        .args(args)
        .current_dir(workspace())
        .output()
        .unwrap()
}

/// What `changes/` under `root` holds, by name, in order.
fn changes(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join("changes"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn changelog(root: &Path) -> String {
    fs::read_to_string(root.join("CHANGELOG.md")).unwrap()
}

/// Runs the script with `args`, which it must refuse with exit 1 and a reason that contains
/// `reason`, leaving the changelog and `changes/` as they were.
fn assert_refused(scratch: &Scratch, args: &[&str], reason: &str) {
    let root = &scratch.0;
    let (before, held) = (changelog(root), changes(root));
    let output = run(root, args);
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let report = stderr(&output);
    assert!(
        report.starts_with("changelog: ") && report.contains(reason),
        "{report}"
    );
    assert_eq!(changelog(root), before);
    assert_eq!(changes(root), held);
}

/// Runs the script with `args`, which it must accept, and returns the changelog it wrote.
fn written(scratch: &Scratch, args: &[&str]) -> String {
    let output = run(&scratch.0, args);
    assert!(output.status.success(), "{}", stderr(&output));
    changelog(&scratch.0)
}

#[test]
fn the_entry_is_headed_with_the_version_and_the_date_given() {
    let scratch = tree(CHANGELOG, &[("a.md", &change("added", "A lead.\n"))]);
    let text = written(&scratch, &["1.1.0", "2026-02-02"]);
    assert!(text.contains("\n## 1.1.0 (2026-02-02)\n"), "{text}");
}

#[test]
fn the_entry_is_dated_today_in_utc_where_no_date_is_given() {
    let scratch = tree(CHANGELOG, &[("a.md", &change("added", "A lead.\n"))]);
    // A run that straddles midnight in UTC may give either day.
    let before = today();
    let text = written(&scratch, &["1.1.0"]);
    let after = today();
    assert!(
        [before, after]
            .iter()
            .any(|day| text.contains(&format!("\n## 1.1.0 ({day})\n"))),
        "{text}"
    );
}

/// Today's date in UTC, `YYYY-MM-DD`.
fn today() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    PublishedAt::from_unix_seconds(now).unwrap().to_string()[..10].to_owned()
}

#[test]
fn the_entry_stands_above_every_entry_the_changelog_holds() {
    let scratch = tree(CHANGELOG, &[("a.md", &change("fixed", "A lead.\n"))]);
    assert_eq!(
        written(&scratch, &["1.1.0", "2026-02-02"]),
        "# Changelog\n\nIntro.\n\n## 1.1.0 (2026-02-02)\n\n### Fixed\n\n- **A lead.**\n\n\
         ## 1.0.0 (2026-01-01)\n\n- **Old.**\n"
    );
}

#[test]
fn the_entry_gives_each_kind_a_heading_in_order_and_none_to_a_kind_no_file_names() {
    let files = [
        ("a.md", change("fixed", "Fixed.\n")),
        ("b.md", change("added", "Added.\n")),
        (
            "c.md",
            change("breaking", "Broke.\n\nMigration: mend it.\n"),
        ),
        ("d.md", change("security", "Secured.\n")),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    let text = written(&tree(CHANGELOG, &files), &["1.1.0", "2026-02-02"]);
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with("### ")).collect();
    assert_eq!(
        headings,
        ["### Breaking", "### Security", "### Added", "### Fixed"]
    );
}

#[test]
fn each_change_file_is_a_bullet_that_opens_with_its_lead_in_bold() {
    let body = "A lead that\nwraps.\n\nIts paragraph\ngoes on.\n\nMigration: rename\nit.\n";
    let scratch = tree(CHANGELOG, &[("a.md", &change("breaking", body))]);
    let text = written(&scratch, &["1.1.0", "2026-02-02"]);
    let bullet =
        "- **A lead that\n  wraps.** Its paragraph\n  goes on.\n\n  Migration: rename\n  it.\n";
    assert!(text.contains(bullet), "{text}");
}

#[test]
fn the_bullets_under_one_heading_follow_the_change_files_names() {
    let files = [
        ("b.md", change("changed", "Second.\n")),
        ("a-z.md", change("changed", "First.\n")),
        ("c.md", change("changed", "Third.\n")),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    let text = written(&tree(CHANGELOG, &files), &["1.1.0", "2026-02-02"]);
    assert!(
        text.contains("- **First.**\n- **Second.**\n- **Third.**\n"),
        "{text}"
    );
}

#[test]
fn the_change_files_are_removed_and_the_readme_is_kept() {
    let scratch = tree(
        CHANGELOG,
        &[
            ("a.md", &change("added", "A.\n")),
            ("b.md", &change("fixed", "B.\n")),
        ],
    );
    written(&scratch, &["1.1.0", "2026-02-02"]);
    assert_eq!(changes(&scratch.0), ["README.md"]);
}

#[test]
fn an_empty_changes_directory_is_refused() {
    assert_refused(
        &tree(CHANGELOG, &[]),
        &["1.1.0", "2026-02-02"],
        "changes/ holds no change file",
    );
}

#[test]
fn a_change_file_of_no_known_kind_is_refused_naming_it() {
    let files = [
        ("a.md", change("added", "A.\n")),
        ("b.md", change("improved", "B.\n")),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    assert_refused(
        &tree(CHANGELOG, &files),
        &["1.1.0"],
        "changes/b.md names no kind",
    );
    assert_refused(
        &tree(CHANGELOG, &[("c.md", "No front matter.\n")]),
        &["1.1.0"],
        "changes/c.md names no kind",
    );
}

#[test]
fn a_version_the_changelog_already_holds_is_refused() {
    assert_refused(
        &tree(CHANGELOG, &[("a.md", &change("added", "A.\n"))]),
        &["1.0.0", "2026-02-02"],
        "already holds an entry for 1.0.0",
    );
}
