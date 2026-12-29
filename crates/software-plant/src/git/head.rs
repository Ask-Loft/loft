//! The commit checked out and how it came to be, as the git simulator scripts it: the head
//! commit, the reflog of `HEAD` with the newest entry first, the paths each scripted commit
//! changes against its first parent, or holds where it has none, and the commits the head
//! reaches as `git log` gives them, with the lines each changed, and those of each scripted range
//! that does not end at the head, such as the commits a base holds since the head left it, or as
//! `git rev-list --count` gives how many they are.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{GitScenario, Reply, Repository, nul_ended};

/// What git prints, with exit code 128, for a revision that names no commit.
fn unknown_revision(revision: &str) -> String {
    format!(
        "fatal: ambiguous argument '{revision}': unknown revision or path not in the working \
tree.\nUse '--' to separate paths from revisions, like this:\n\
'git <command> [<revision>...] -- [<file>...]'\n"
    )
}

/// The time of the first reflog entry a builder scripts without one, in seconds.
const FIRST_ENTRY: u64 = 1_700_000_000;

/// The calls with which Loft reads the commit checked out and the commits made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HeadCall {
    /// `git rev-parse -q --verify HEAD`
    Commit,
    /// `git diff-tree --root --no-commit-id --name-only --no-renames -r -z <commit>`
    Files,
    /// `git log -g -z --date=unix -n <count> --format=%H%x09%gd%x09%gs HEAD`
    Reflog,
    /// `git log --reverse --no-renames --numstat -z --format=<COMMITS_FORMAT> <from>..HEAD`, or
    /// `HEAD` alone for every commit, or a scripted range `<from>..<to>`.
    Log,
    /// `git rev-list --count <range>`, for any range `Log` answers.
    Count,
}

/// The format of each commit `HeadCall::Log` prints, before the lines it changed.
pub const COMMITS_FORMAT: &str = "--format=commit%x09%H%x09%at%x09%an%x09%ae%x09%s";

/// The commit checked out, the reflog of `HEAD` and the paths of each scripted commit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Head {
    /// The commit checked out, or none before the first commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The reflog of `HEAD`, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reflog: Vec<Logged>,
    /// The paths each commit changes, from the top level, by the commit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, Vec<String>>,
    /// The commits the head reaches, oldest first, as `git log` gives them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<Made>,
    /// The commits `git log` gives each range that does not end at the head, oldest first, by the
    /// range, such as `<merge base>..refs/remotes/origin/develop`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ranges: BTreeMap<String, Vec<Made>>,
}

/// A commit as `git log` gives it: its id, its author's name and email, its time in seconds,
/// its subject, and the lines it changed in each file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Made {
    pub commit: String,
    pub author: String,
    pub email: String,
    pub at: u64,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<Changed>,
}

/// The lines a commit added to and removed from one file; none for a binary file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Changed {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u64>,
}

impl Head {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// One reflog entry: the commit `HEAD` came to name, when in seconds, and its subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Logged {
    pub commit: String,
    pub at: u64,
    pub subject: String,
}

impl GitScenario {
    /// The same repository with `HEAD` moved to `commit` at `at` seconds, its reflog entry
    /// subject `subject`, the commit changing `files`.
    #[must_use]
    pub fn logged(mut self, commit: &str, at: u64, subject: &str, files: &[&str]) -> Self {
        let head = &mut self.repository_mut().head;
        head.commit = Some(commit.to_owned());
        head.reflog.insert(
            0,
            Logged {
                commit: commit.to_owned(),
                at,
                subject: subject.to_owned(),
            },
        );
        head.files.insert(
            commit.to_owned(),
            files.iter().map(|file| (*file).to_owned()).collect(),
        );
        self
    }

    /// The same repository in which `commit`, checked out or not, such as one a stopped rebase
    /// replays, changes `files`.
    #[must_use]
    pub fn changing(mut self, commit: &str, files: &[&str]) -> Self {
        let files = files.iter().map(|file| (*file).to_owned()).collect();
        self.repository_mut()
            .head
            .files
            .insert(commit.to_owned(), files);
        self
    }

    /// The same repository with `commit`, changing `files`, committed on top of it.
    #[must_use]
    pub fn committed(self, commit: &str, files: &[&str]) -> Self {
        let at = self.next_entry();
        self.logged(commit, at, &format!("commit: {commit}"), files)
    }

    /// The same repository with `HEAD` moved to `commit`, changing `files`, by a call whose
    /// reflog subject is `subject`, such as `checkout: moving from a to b`.
    #[must_use]
    pub fn moved(self, commit: &str, subject: &str, files: &[&str]) -> Self {
        let at = self.next_entry();
        self.logged(commit, at, subject, files)
    }

    /// The same repository with `made` committed on top of the commits the head reaches, and
    /// checked out.
    #[must_use]
    pub fn made(mut self, made: Made) -> Self {
        let head = &mut self.repository_mut().head;
        head.commit = Some(made.commit.clone());
        head.made.push(made);
        self
    }

    /// The same repository in which `git log` gives `range`, one that does not end at the head,
    /// such as `<merge base>..refs/remotes/origin/develop`, the commits `made`, oldest first.
    #[must_use]
    pub fn logging(mut self, range: &str, made: &[Made]) -> Self {
        self.repository_mut()
            .head
            .ranges
            .insert(range.to_owned(), made.to_vec());
        self
    }

    /// The same repository, whose reflog of `HEAD` holds an entry for each of `subjects`, newest
    /// first, each naming the commit checked out, or none before the first commit; with none,
    /// `HEAD` has no reflog.
    #[must_use]
    pub fn with_head_reflog(mut self, subjects: &[&str]) -> Self {
        let head = &mut self.repository_mut().head;
        let commit = head.commit.clone().unwrap_or_else(|| "0".repeat(40));
        let newest = FIRST_ENTRY + subjects.len() as u64;
        head.reflog = (subjects.iter().zip(1..))
            .map(|(subject, age)| Logged {
                commit: commit.clone(),
                at: newest - age,
                subject: (*subject).to_owned(),
            })
            .collect();
        self
    }

    /// The same repository on a branch with no commit yet, as `git switch --orphan` leaves it:
    /// the reflog of the other branches stays.
    #[must_use]
    pub fn orphan(mut self) -> Self {
        self.repository_mut().head.commit = None;
        self
    }

    fn next_entry(&self) -> u64 {
        let reflog = self
            .repository
            .as_ref()
            .map_or(0, |repository| repository.head.reflog.len());
        FIRST_ENTRY + reflog as u64
    }
}

pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(HeadCall, Vec<&'a str>)> {
    match rest {
        ["rev-parse", "-q", "--verify", "HEAD"] => Some((HeadCall::Commit, vec![])),
        [
            "diff-tree",
            "--root",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-r",
            "-z",
            commit,
        ] => Some((HeadCall::Files, vec![*commit])),
        [
            "log",
            "-g",
            "-z",
            "--date=unix",
            "-n",
            count,
            "--format=%H%x09%gd%x09%gs",
            "HEAD",
        ] => Some((HeadCall::Reflog, vec![*count])),
        [
            "log",
            "--reverse",
            "--no-renames",
            "--numstat",
            "-z",
            format,
            range,
        ] if *format == COMMITS_FORMAT => Some((HeadCall::Log, vec![*range])),
        ["rev-list", "--count", range] => Some((HeadCall::Count, vec![*range])),
        _ => None,
    }
}

/// The commits after `from`, or every commit where it is none, or those of a scripted range,
/// oldest first; for a range that names no commit the head reaches, and is not scripted, what git
/// prints.
fn commits<'a>(range: &str, head: &'a Head) -> Result<&'a [Made], Reply> {
    if let Some(made) = head.ranges.get(range) {
        return Ok(made);
    }
    let from = match range.strip_suffix("..HEAD") {
        Some(from) => Some(from),
        None if range == "HEAD" => None,
        None => return Err(Reply::fail(128, unknown_revision(range))),
    };
    if head.commit.is_none() {
        return Err(Reply::fail(128, unknown_revision(range)));
    }
    let start = match from {
        None => 0,
        Some(from) => {
            let invalid = || Reply::fail(128, format!("fatal: Invalid revision range {range}\n"));
            let at = head.made.iter().position(|made| made.commit == from);
            at.ok_or_else(invalid)? + 1
        }
    };
    Ok(&head.made[start..])
}

/// The commits `made` as `git log` prints them in [`COMMITS_FORMAT`] with `--numstat -z`.
fn printed(made: &[Made]) -> Vec<u8> {
    let mut out = Vec::new();
    for made in made {
        let line = format!(
            "commit\t{}\t{}\t{}\t{}\t{}\0",
            made.commit, made.at, made.author, made.email, made.subject
        );
        out.extend_from_slice(line.as_bytes());
        if !made.changed.is_empty() {
            out.push(b'\n');
        }
        for changed in &made.changed {
            let count =
                |lines: Option<u64>| lines.map_or_else(|| "-".to_owned(), |n| n.to_string());
            let entry = format!(
                "{}\t{}\t{}\0",
                count(changed.added),
                count(changed.removed),
                changed.path
            );
            out.extend_from_slice(entry.as_bytes());
        }
    }
    out
}

/// The head commit's id on a line, or exit 1 with nothing where none is checked out; a
/// commit's paths, sorted and each ended by a NUL; the newest reflog entries, each ended by a
/// NUL; and for a revision that names no commit, what git prints.
pub(super) fn answer(call: HeadCall, operands: &[&str], repository: &Repository) -> Reply {
    let head = &repository.head;
    match call {
        HeadCall::Commit => match &head.commit {
            Some(commit) => Reply::ok(format!("{commit}\n")),
            None => Reply::fail(1, ""),
        },
        HeadCall::Files => {
            let named = match operands[0] {
                "HEAD" => head.commit.as_deref(),
                commit => Some(commit),
            };
            match named.and_then(|commit| head.files.get(commit)) {
                Some(files) => nul_ended(files.iter().map(String::as_str).collect()),
                None => Reply::fail(128, unknown_revision(operands[0])),
            }
        }
        HeadCall::Reflog => {
            if head.commit.is_none() {
                return Reply::fail(128, unknown_revision("HEAD"));
            }
            let count = operands[0].parse().unwrap_or(usize::MAX);
            let mut out = Vec::new();
            for entry in head.reflog.iter().take(count) {
                let record = format!(
                    "{}\tHEAD@{{{}}}\t{}\0",
                    entry.commit, entry.at, entry.subject
                );
                out.extend_from_slice(record.as_bytes());
            }
            Reply::ok(out)
        }
        // Each commit of the range as a NUL-ended line of `COMMITS_FORMAT`, followed, where it
        // changed a file, by a newline and the lines it changed in each file, NUL-ended.
        HeadCall::Log => {
            commits(operands[0], head).map_or_else(|failed| failed, |made| Reply::ok(printed(made)))
        }
        HeadCall::Count => commits(operands[0], head).map_or_else(
            |failed| failed,
            |made| Reply::ok(format!("{}\n", made.len())),
        ),
    }
}
