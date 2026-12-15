//! The commit checked out and how it came to be, as the git simulator scripts it: the head
//! commit, the reflog of `HEAD` with the newest entry first, and the paths each scripted commit
//! changes against its first parent, or holds where it has none.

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
}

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
        _ => None,
    }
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
    }
}
