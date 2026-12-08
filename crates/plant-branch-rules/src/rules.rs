//! The rules of the history, over the commits a branch adds to its base: a change of the
//! specification is committed alone, the branch's first change of the specification comes before
//! its first change of code, and only the version the branch sets gains an entry in
//! `CHANGELOG.md`.

use std::fmt;
use std::io::{self, Write};

/// The directory of the specification.
const SPEC: &str = "spec/";

/// The files a commit of the specification may change beside it: the trace, whose links
/// `loft reconcile --accept` reviews again, and the lock a publish writes.
const BESIDE_SPEC: [&str; 2] = ["loft.trace.yaml", "loft.lock.json"];

/// The directories whose files are code.
const CODE: [&str; 5] = ["crates/", "plugins/", "npm/", "scripts/", "schemas/"];

/// How many characters of a commit's id name it.
const SHORT: usize = 8;

/// How many paths a finding names before it counts the rest.
const NAMED: usize = 3;

/// One commit the branch adds: its id, its subject and the paths it changes, each from the top
/// level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub subject: String,
    pub files: Vec<String>,
}

/// What the rules read of a branch: its commits since the merge base, oldest first;
/// `CHANGELOG.md` at the merge base and at `HEAD`; and the version of `loft` at `HEAD`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub commits: Vec<Commit>,
    pub changelog_before: String,
    pub changelog_after: String,
    pub version: String,
}

/// A broken rule: what breaks it, a commit or a file, and the rule with how to keep it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub at: String,
    pub rule: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.at, self.rule)
    }
}

/// Each rule `history` breaks: the commits in their order, then `CHANGELOG.md`.
#[must_use]
pub fn findings(history: &History) -> Vec<Finding> {
    let commits = &history.commits;
    let mut found: Vec<(usize, Finding)> = commits
        .iter()
        .enumerate()
        .filter_map(|(index, commit)| Some((index, mixed(commit)?)))
        .collect();
    found.extend(code_first(commits));
    found.sort_by_key(|(index, _)| *index);
    found
        .into_iter()
        .map(|(_, finding)| finding)
        .chain(unreleased_entries(history))
        .collect()
}

/// Writes each finding on `out`, one for each line, and a closing line, and says whether there
/// was none.
///
/// # Errors
///
/// `out` cannot be written.
pub fn report(findings: &[Finding], out: &mut impl Write) -> io::Result<bool> {
    for finding in findings {
        writeln!(out, "{finding}")?;
    }
    if findings.is_empty() {
        writeln!(
            out,
            "branch-rules: the branch keeps the rules of the history"
        )?;
    } else {
        writeln!(
            out,
            "branch-rules: {} findings; rewrite the branch's commits before it merges",
            findings.len()
        )?;
    }
    Ok(findings.is_empty())
}

/// A commit named by its short id and its subject.
fn named(commit: &Commit) -> String {
    let short = commit.id.get(..SHORT).unwrap_or(&commit.id);
    format!("{short} {}", commit.subject)
}

fn changes_spec(commit: &Commit) -> bool {
    commit.files.iter().any(|file| file.starts_with(SPEC))
}

fn changes_code(commit: &Commit) -> bool {
    commit
        .files
        .iter()
        .any(|file| CODE.iter().any(|code| file.starts_with(code)))
}

/// The finding of a commit that changes the specification and a path beside it that a commit of
/// the specification may not change.
fn mixed(commit: &Commit) -> Option<Finding> {
    if !changes_spec(commit) {
        return None;
    }
    let others: Vec<&str> = commit
        .files
        .iter()
        .map(String::as_str)
        .filter(|file| !file.starts_with(SPEC) && !BESIDE_SPEC.contains(file))
        .collect();
    if others.is_empty() {
        return None;
    }
    let mut paths: Vec<String> = others
        .iter()
        .take(NAMED)
        .map(|path| format!("`{path}`"))
        .collect();
    if others.len() > NAMED {
        paths.push(format!("{} more", others.len() - NAMED));
    }
    Some(Finding {
        at: named(commit),
        rule: format!(
            "changes `spec/` and {}; commit the specification alone",
            paths.join(", ")
        ),
    })
}

/// The finding of the branch's first commit that changes code, with its place among the
/// commits, where it comes before the branch's first commit that changes the specification.
fn code_first(commits: &[Commit]) -> Option<(usize, Finding)> {
    let first_spec = commits.iter().position(changes_spec)?;
    let first_code = commits.iter().position(changes_code)?;
    let finding = Finding {
        at: named(&commits[first_code]),
        rule: format!(
            "changes code before the branch's first change of `spec/`, {}; commit the \
             specification first",
            commits[first_spec].id.get(..SHORT).unwrap_or_default()
        ),
    };
    (first_code < first_spec).then_some((first_code, finding))
}

/// The findings of each version heading that `CHANGELOG.md` gains on the branch and that names
/// a version other than the one the branch gives `loft`.
fn unreleased_entries(history: &History) -> Vec<Finding> {
    let before: Vec<&str> = headings(&history.changelog_before)
        .map(|(version, _)| version)
        .collect();
    headings(&history.changelog_after)
        .filter(|(version, _)| !before.contains(version) && *version != history.version)
        .map(|(_, heading)| Finding {
            at: "CHANGELOG.md".to_owned(),
            rule: format!(
                "adds `{heading}`, an entry for a version the branch does not set (`loft` is {}); \
                 describe the change in a file under `changes/`",
                history.version
            ),
        })
        .collect()
}

/// Each version heading of a changelog, with the version it names.
fn headings(changelog: &str) -> impl Iterator<Item = (&str, &str)> {
    changelog.lines().filter_map(|line| {
        let version = line.strip_prefix("## ")?.split_whitespace().next()?;
        version
            .starts_with(|first: char| first.is_ascii_digit())
            .then_some((version, line))
    })
}
