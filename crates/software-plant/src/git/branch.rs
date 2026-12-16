//! A branch's history as the git simulator scripts it for the branch check: the commits the
//! branch adds after a commit, merges included, each after its parents, with its parents, its
//! subject and the paths it changes; and the text of a file at a revision.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{GitScenario, Reply, Repository, UNSCRIPTED};

/// The calls with which the branch check reads a branch's commits and files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BranchCall {
    /// `git log --reverse --topo-order -z --format=%H%x09%P%x09%s <commit>..HEAD`
    Commits,
    /// `git show <revision>:<path>`
    Show,
}

/// The commits a branch adds after each commit, and the text of files at revisions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Branch {
    /// The commits after each commit, each after its parents, by that commit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub commits: BTreeMap<String, Vec<Committed>>,
    /// The text of each file at a revision, by `<revision>:<path>`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shown: BTreeMap<String, String>,
}

impl Branch {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// One commit of a branch: its id, its parents and its subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Committed {
    pub commit: String,
    pub parents: Vec<String>,
    pub subject: String,
}

impl GitScenario {
    /// The same repository in which the branch adds, after the commits it already adds after
    /// `base`, the commit `commit` with the subject `subject`, which changes `files`, each from
    /// the top level. Its parent is the last commit it adds after `base`, or `base`.
    #[must_use]
    pub fn committed_after(
        mut self,
        base: &str,
        commit: &str,
        subject: &str,
        files: &[&str],
    ) -> Self {
        let parent = self
            .repository_mut()
            .branch_history
            .commits
            .get(base)
            .and_then(|commits| commits.last())
            .map_or_else(|| base.to_owned(), |last| last.commit.clone());
        self.committed_from(base, commit, &[parent.as_str()], subject, files)
    }

    /// The same repository in which the branch adds, after the commits it already adds after
    /// `base`, the commit `commit` of `parents`, the first first, with the subject `subject`,
    /// which changes `files`: a merge, which changes none, where it names more than one parent.
    #[must_use]
    pub fn committed_from(
        mut self,
        base: &str,
        commit: &str,
        parents: &[&str],
        subject: &str,
        files: &[&str],
    ) -> Self {
        let repository = self.repository_mut();
        repository
            .branch_history
            .commits
            .entry(base.to_owned())
            .or_default()
            .push(Committed {
                commit: commit.to_owned(),
                parents: parents.iter().map(|parent| (*parent).to_owned()).collect(),
                subject: subject.to_owned(),
            });
        repository.head.files.insert(
            commit.to_owned(),
            files.iter().map(|file| (*file).to_owned()).collect(),
        );
        self
    }

    /// The same repository in which the file at `path`, from the top level, holds `text` at
    /// `revision`.
    #[must_use]
    pub fn shown(mut self, revision: &str, path: &str, text: &str) -> Self {
        self.repository_mut()
            .branch_history
            .shown
            .insert(format!("{revision}:{path}"), text.to_owned());
        self
    }
}

/// The call the arguments make and its operand, after any `-C` pairs were taken off.
pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(BranchCall, Vec<&'a str>)> {
    match rest {
        [
            "log",
            "--reverse",
            "--topo-order",
            "-z",
            "--format=%H%x09%P%x09%s",
            range,
        ] => Some((BranchCall::Commits, vec![range.strip_suffix("..HEAD")?])),
        ["show", object] if object.contains(':') => Some((BranchCall::Show, vec![*object])),
        _ => None,
    }
}

/// The commits after a commit, each its id, its parents joined by spaces and its subject, joined
/// by tabs and ended by a NUL; or
/// the text of a file at a revision, and git's refusal where the scenario gives it none.
pub(super) fn answer(call: BranchCall, operands: &[&str], repository: &Repository) -> Reply {
    let history = &repository.branch_history;
    match call {
        BranchCall::Commits => match history.commits.get(operands[0]) {
            Some(commits) => {
                let mut out = Vec::new();
                for committed in commits {
                    let record = format!(
                        "{}\t{}\t{}\0",
                        committed.commit,
                        committed.parents.join(" "),
                        committed.subject
                    );
                    out.extend_from_slice(record.as_bytes());
                }
                Reply::ok(out)
            }
            None => Reply::fail(
                UNSCRIPTED,
                format!(
                    "software-plant: no commits scripted after {}\n",
                    operands[0]
                ),
            ),
        },
        BranchCall::Show => {
            if let Some(text) = history.shown.get(operands[0]) {
                return Reply::ok(text.clone());
            }
            let (revision, path) = operands[0].split_once(':').unwrap_or_default();
            Reply::fail(
                128,
                format!("fatal: path '{path}' does not exist in '{revision}'\n"),
            )
        }
    }
}
