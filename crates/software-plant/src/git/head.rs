//! The commit checked out, as the git simulator scripts it: its object id, and the paths it
//! changes against its first parent, or holds where it has none.

use serde::{Deserialize, Serialize};

use super::{GitScenario, Reply, Repository};

/// What git prints, with exit code 128, for `diff-tree … HEAD` before the first commit.
const NO_HEAD: &str = "fatal: ambiguous argument 'HEAD': unknown revision or path not in the \
working tree.\nUse '--' to separate paths from revisions, like this:\n\
'git <command> [<revision>...] -- [<file>...]'\n";

/// The calls with which Loft reads the commit checked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HeadCall {
    /// `git rev-parse -q --verify HEAD`
    Commit,
    /// `git diff-tree --root --no-commit-id --name-only --no-renames -r -z HEAD`
    Files,
}

/// The commit checked out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Head {
    pub commit: String,
    /// The paths the commit changes, from the top level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

impl GitScenario {
    /// The same repository with `commit` checked out, changing `files`.
    #[must_use]
    pub fn head(mut self, commit: &str, files: &[&str]) -> Self {
        self.repository_mut().head = Some(Head {
            commit: commit.to_owned(),
            files: files.iter().map(|file| (*file).to_owned()).collect(),
        });
        self
    }
}

pub(super) fn parse(rest: &[&str]) -> Option<HeadCall> {
    match rest {
        ["rev-parse", "-q", "--verify", "HEAD"] => Some(HeadCall::Commit),
        [
            "diff-tree",
            "--root",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-r",
            "-z",
            "HEAD",
        ] => Some(HeadCall::Files),
        _ => None,
    }
}

/// The head commit's id on a line, or exit 1 with nothing where none is checked out; its paths,
/// sorted and each ended by a NUL, or what git prints for `HEAD` before the first commit.
pub(super) fn answer(call: HeadCall, repository: &Repository) -> Reply {
    match (call, &repository.head) {
        (HeadCall::Commit, Some(head)) => Reply::ok(format!("{}\n", head.commit)),
        (HeadCall::Commit, None) => Reply::fail(1, ""),
        (HeadCall::Files, Some(head)) => {
            let mut files: Vec<&str> = head.files.iter().map(String::as_str).collect();
            files.sort_unstable();
            files.dedup();
            let mut out = Vec::new();
            for file in files {
                out.extend_from_slice(file.as_bytes());
                out.push(0);
            }
            Reply::ok(out)
        }
        (HeadCall::Files, None) => Reply::fail(128, NO_HEAD),
    }
}
