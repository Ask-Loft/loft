//! The rules of the history, over the commits a branch adds to its base: a change of the
//! specification is committed alone, and so is a rewrite of v1's reference outputs; each branch
//! the history brings makes its first change of the specification before its first change of
//! code; and a commit adds to `CHANGELOG.md` only the entry of the version `loft` has at it.

use std::fmt;
use std::io::{self, Write};

use crate::branches::branches;
use crate::commit::Commit;

/// The directory of the specification.
const SPEC: &str = "spec/";

/// The directory of v1's reference outputs, and the names of the outputs a v1 implementation
/// writes there beside each export.
const V1: &str = "testdata/v1/";
const V1_OUTPUTS: [&str; 2] = ["v1-lint.json", "v1-ears.json"];

/// The directories whose files are code.
const CODE: [&str; 5] = ["crates/", "plugins/", "npm/", "scripts/", "schemas/"];

/// The files at the top of the repository that are code: the workspace's manifest and lock, and
/// the toolchain.
const ROOT_CODE: [&str; 3] = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"];

/// A kind of change a commit makes alone: what it is, whether a path is one of it, the paths a
/// commit of it may change beside it, and what a finding tells.
struct Alone {
    what: &'static str,
    holds: fn(&str) -> bool,
    beside: &'static [&'static str],
    advice: &'static str,
}

/// The changes a commit makes alone: the specification, which may bring the trace, whose links
/// `loft reconcile --accept` reviews again, and the lock a publish writes; and a rewrite of v1's
/// reference outputs, which brings their record.
const ALONE: [Alone; 2] = [
    Alone {
        what: "`spec/`",
        holds: is_spec,
        beside: &["loft.trace.yaml", "loft.lock.json"],
        advice: "commit the specification alone",
    },
    Alone {
        what: "v1's reference outputs",
        holds: is_v1_output,
        beside: &["testdata/v1/outputs.sha256"],
        advice: "commit a rewrite from v1 alone",
    },
];

/// How many characters of a commit's id name it.
const SHORT: usize = 8;

/// How many paths a finding names before it counts the rest.
const NAMED: usize = 3;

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

/// Each rule that `commits`, each after its parents, break, in the order of the commits.
#[must_use]
pub fn findings(commits: &[Commit]) -> Vec<Finding> {
    let mut found: Vec<(usize, Finding)> = commits
        .iter()
        .enumerate()
        .flat_map(|(index, commit)| {
            ALONE
                .iter()
                .filter_map(move |alone| Some((index, mixed(commit, alone)?)))
                .chain(
                    unreleased_entries(commit)
                        .into_iter()
                        .map(move |finding| (index, finding)),
                )
        })
        .collect();
    found.extend(
        branches(commits)
            .iter()
            .filter_map(|branch| code_first(commits, branch)),
    );
    found.sort_by_key(|(index, _)| *index);
    found.into_iter().map(|(_, finding)| finding).collect()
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

/// A commit's id as a finding names it.
fn short(id: &str) -> &str {
    id.get(..SHORT).unwrap_or(id)
}

/// A commit named by its short id and its subject.
fn named(commit: &Commit) -> String {
    format!("{} {}", short(&commit.id), commit.subject)
}

fn is_spec(path: &str) -> bool {
    path.starts_with(SPEC)
}

fn is_v1_output(path: &str) -> bool {
    path.strip_prefix(V1)
        .and_then(|rest| rest.rsplit('/').next())
        .is_some_and(|name| V1_OUTPUTS.contains(&name))
}

fn is_code(path: &str) -> bool {
    CODE.iter().any(|code| path.starts_with(code)) || ROOT_CODE.contains(&path)
}

fn changes_spec(commit: &Commit) -> bool {
    commit.files.iter().any(|file| is_spec(file))
}

fn changes_code(commit: &Commit) -> bool {
    commit.files.iter().any(|file| is_code(file))
}

/// The finding of a commit that makes the change `alone` describes and changes a path beside it
/// that such a commit may not change.
fn mixed(commit: &Commit, alone: &Alone) -> Option<Finding> {
    if !commit.files.iter().any(|file| (alone.holds)(file)) {
        return None;
    }
    let others: Vec<&str> = commit
        .files
        .iter()
        .map(String::as_str)
        .filter(|file| !(alone.holds)(file) && !alone.beside.contains(file))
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
            "changes {} and {}; {}",
            alone.what,
            paths.join(", "),
            alone.advice
        ),
    })
}

/// The finding of a branch's first commit that changes code, with its place among `commits`,
/// where it comes before the branch's first commit that changes the specification. `branch`
/// holds the places of the branch's commits, oldest first; as `commits` holds each commit after
/// its parents, a place's order is the commits' order.
fn code_first(commits: &[Commit], branch: &[usize]) -> Option<(usize, Finding)> {
    let first_spec = *branch.iter().find(|at| changes_spec(&commits[**at]))?;
    let first_code = *branch.iter().find(|at| changes_code(&commits[**at]))?;
    let finding = Finding {
        at: named(&commits[first_code]),
        rule: format!(
            "changes code before the branch's first change of `spec/`, {}; commit the \
             specification first",
            short(&commits[first_spec].id)
        ),
    };
    (first_code < first_spec).then_some((first_code, finding))
}

/// The findings of each version heading that `commit` adds to `CHANGELOG.md` and that names a
/// version other than the one `loft` has at the commit.
fn unreleased_entries(commit: &Commit) -> Vec<Finding> {
    let Some(changelog) = &commit.changelog else {
        return Vec::new();
    };
    let before: Vec<&str> = headings(&changelog.before)
        .map(|(version, _)| version)
        .collect();
    headings(&changelog.after)
        .filter(|(version, _)| !before.contains(version) && *version != changelog.version)
        .map(|(_, heading)| Finding {
            at: named(commit),
            rule: format!(
                "adds `{heading}` to `CHANGELOG.md`, an entry for a version other than `loft`'s \
                 at the commit, {}; describe the change in a file under `changes/`",
                changelog.version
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
