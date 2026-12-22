//! The calls with which Yard Client finds Yard Log of a worktree, as the git simulator scripts
//! them: the top of the worktree, the repository's common directory, whether git ignores a
//! path, a name of git's configuration, whether a revision holds a path, a branch's reflog,
//! whether a branch is local, the branch it tracks, the repository's worktrees, the commits of the
//! branch checked out that added a path, whether one commit holds another, and the commit a
//! revision names.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{GitScenario, NOT_A_REPOSITORY, Reply, Repository};

/// The calls of Yard Client's store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum YardCall {
    /// `git rev-parse --show-toplevel`
    TopLevel,
    /// `git rev-parse --git-common-dir`
    CommonDir,
    /// `git rev-parse --show-toplevel --git-common-dir --git-path <name>`
    Locate,
    /// `git check-ignore -q <path>`
    Ignored,
    /// `git config --get <name>`
    Config,
    /// `git config --type=bool --get <name>`
    Flag,
    /// `git rev-parse -q --verify <revision>:<path>`
    ObjectAt,
    /// `git reflog show --format=%gs refs/heads/<branch> --`
    Reflog,
    /// `git show-ref --verify -q refs/heads/<branch>`
    ShowRef,
    /// `git for-each-ref --format=%(upstream:short) refs/heads/<branch>`
    Upstream,
    /// `git worktree list --porcelain`
    WorktreeList,
    /// `git log --first-parent --diff-filter=A --format=%ct -- <path>`
    Added,
    /// `git merge-base --is-ancestor <commit> <of>`
    IsAncestor,
    /// `git rev-parse -q --verify <revision>^{commit}`
    CommitOf,
}

/// What a revision ends with where a call asks for the commit it names.
const PEELED: &str = "^{commit}";

/// A worktree of the repository, as `git worktree list` names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Worktree {
    pub path: String,
    /// The commit its HEAD names: all zeros before the first commit.
    pub head: String,
    /// Its branch, or none on a detached HEAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// What a repository holds for Yard Client's calls.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Yard {
    /// What `--git-common-dir` prints; the `.git` that `--git-path` is under when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common_dir: Option<String>,
    /// The paths git ignores, each as `check-ignore` is given it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<String>,
    /// The object id of each `<revision>:<path>` a revision holds.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub objects: BTreeMap<String, String>,
    /// The subject of each entry of a branch's reflog, newest first, by the branch.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reflogs: BTreeMap<String, Vec<String>>,
    /// The local branches beside the one checked out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<String>,
    /// The upstream of each local branch that tracks one, short as git names it, by the branch.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub upstreams: BTreeMap<String, String>,
    /// The repository's worktrees, the main one first; with none, the worktree the call runs in
    /// alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worktrees: Vec<Worktree>,
    /// The time in seconds of each commit of the checked-out branch's first-parent chain that
    /// added a path, newest first, by the path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub added: BTreeMap<String, Vec<u64>>,
    /// Whether a commit is an ancestor of another, or the other itself, by `<commit> <of>`; a pair
    /// the scenario does not give names a commit git does not hold.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ancestry: BTreeMap<String, bool>,
    /// The full id of the commit each revision names, by the revision; a full commit id that an
    /// [`Self::ancestry`] pair names names itself, and any other revision no commit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub revisions: BTreeMap<String, String>,
}

impl Yard {
    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl GitScenario {
    /// The same repository whose common directory `--git-common-dir` prints as `dir`, as in a
    /// linked worktree, whose git directory lies under it.
    #[must_use]
    pub fn common_dir(mut self, dir: &str, git_dir: &str) -> Self {
        let repository = self.repository_mut();
        repository.yard.common_dir = Some(dir.to_owned());
        repository.git_dir = Some(git_dir.to_owned());
        self
    }

    /// The same repository, in which git ignores `path` as `check-ignore` is given it.
    #[must_use]
    pub fn ignoring(mut self, path: &str) -> Self {
        self.repository_mut().yard.ignored.push(path.to_owned());
        self
    }

    /// The same repository, in which `branch`'s reflog holds an entry for each of `subjects`,
    /// newest first; with none, its reflog is empty.
    #[must_use]
    pub fn with_reflog(mut self, branch: &str, subjects: &[&str]) -> Self {
        self.repository_mut().yard.reflogs.insert(
            branch.to_owned(),
            subjects.iter().map(|&subject| subject.to_owned()).collect(),
        );
        self
    }

    /// The same repository, holding the local branch `branch` beside the one checked out, where
    /// it is neither that one nor held already.
    #[must_use]
    pub fn with_branch(mut self, branch: &str) -> Self {
        let repository = self.repository_mut();
        if !held(repository, branch) {
            repository.yard.branches.push(branch.to_owned());
        }
        self
    }

    /// The same repository, in which the local branch `branch` tracks `upstream`, named short as
    /// git names it, such as `origin/develop` for a remote's branch or `main` for a local one.
    /// A `branch` other than the one checked out is held beside it.
    #[must_use]
    pub fn tracking(self, branch: &str, upstream: &str) -> Self {
        let mut tracked = self.with_branch(branch);
        tracked
            .repository_mut()
            .yard
            .upstreams
            .insert(branch.to_owned(), upstream.to_owned());
        tracked
    }

    /// The same repository, whose checked-out branch was created from `from` with
    /// `git switch -c`, and in which `from` is a local branch.
    #[must_use]
    pub fn cut_from(mut self, from: &str) -> Self {
        let branch = self.repository_mut().branch.clone().unwrap_or_default();
        let subject = format!("branch: Created from {from}");
        self.with_branch(from)
            .with_reflog(&branch, &[subject.as_str()])
    }

    /// The same repository, with the worktree at `path`, whose HEAD names `head` on `branch`, or
    /// is detached where none is given, listed after those before it.
    #[must_use]
    pub fn with_worktree(mut self, path: &str, head: &str, branch: Option<&str>) -> Self {
        self.repository_mut().yard.worktrees.push(Worktree {
            path: path.to_owned(),
            head: head.to_owned(),
            branch: branch.map(str::to_owned),
        });
        self
    }

    /// The same repository, in which the commits of the checked-out branch's first-parent chain
    /// that added `path` were made at `at` seconds, newest first, as a merge adds what its first
    /// parent lacked. A log of the path asks for a commit checked out, as `committed` scripts it.
    #[must_use]
    pub fn adding(mut self, path: &str, at: &[u64]) -> Self {
        self.repository_mut()
            .yard
            .added
            .insert(path.to_owned(), at.to_vec());
        self
    }

    /// The same repository, in which `of` holds `commit`, as an ancestor or as itself, where
    /// `holds` says, and else does not, both commits git holds.
    #[must_use]
    pub fn ancestry(mut self, commit: &str, of: &str, holds: bool) -> Self {
        self.repository_mut()
            .yard
            .ancestry
            .insert(format!("{commit} {of}"), holds);
        self
    }

    /// The same repository, in which the revision `revision`, such as a branch, a tag or an
    /// abbreviated id, names the commit whose full id is `commit`.
    #[must_use]
    pub fn naming(mut self, revision: &str, commit: &str) -> Self {
        (self.repository_mut().yard.revisions).insert(revision.to_owned(), commit.to_owned());
        self
    }

    /// The same repository, in which `revision` holds `path` as the object `object`.
    #[must_use]
    pub fn holding(mut self, revision: &str, path: &str, object: &str) -> Self {
        self.repository_mut()
            .yard
            .objects
            .insert(format!("{revision}:{path}"), object.to_owned());
        self
    }
}

/// The call the arguments make and its operand, after any `-C` pairs were taken off.
pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(YardCall, Vec<&'a str>)> {
    match rest {
        ["rev-parse", "--show-toplevel"] => Some((YardCall::TopLevel, vec![])),
        ["rev-parse", "--git-common-dir"] => Some((YardCall::CommonDir, vec![])),
        [
            "rev-parse",
            "--show-toplevel",
            "--git-common-dir",
            "--git-path",
            name,
        ] => Some((YardCall::Locate, vec![*name])),
        ["check-ignore", "-q", path] => Some((YardCall::Ignored, vec![*path])),
        ["config", "--get", name] => Some((YardCall::Config, vec![*name])),
        ["config", "--type=bool", "--get", name] => Some((YardCall::Flag, vec![*name])),
        ["rev-parse", "-q", "--verify", object] if object.contains(':') => {
            Some((YardCall::ObjectAt, vec![*object]))
        }
        ["rev-parse", "-q", "--verify", peeled] => {
            Some((YardCall::CommitOf, vec![peeled.strip_suffix(PEELED)?]))
        }
        ["reflog", "show", "--format=%gs", reference, "--"] => {
            Some((YardCall::Reflog, vec![*reference]))
        }
        ["show-ref", "--verify", "-q", reference] => Some((YardCall::ShowRef, vec![*reference])),
        ["for-each-ref", "--format=%(upstream:short)", reference] => {
            Some((YardCall::Upstream, vec![*reference]))
        }
        ["worktree", "list", "--porcelain"] => Some((YardCall::WorktreeList, vec![])),
        [
            "log",
            "--first-parent",
            "--diff-filter=A",
            "--format=%ct",
            "--",
            path,
        ] => Some((YardCall::Added, vec![*path])),
        ["merge-base", "--is-ancestor", commit, of] => {
            Some((YardCall::IsAncestor, vec![*commit, *of]))
        }
        _ => None,
    }
}

/// The directory a call runs in: the last `-C` it names, or the current directory.
pub(super) fn directory(args: &[String]) -> PathBuf {
    let named = args
        .windows(2)
        .filter(|pair| pair[0] == "-C")
        .map(|pair| PathBuf::from(&pair[1]))
        .next_back();
    named.unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// Answers a call outside any repository: git reads its configuration there too.
pub(super) fn outside(call: YardCall) -> Reply {
    match call {
        YardCall::Config | YardCall::Flag => Reply::fail(1, ""),
        _ => Reply::fail(128, NOT_A_REPOSITORY),
    }
}

/// What `rev-parse --show-toplevel` prints from `dir`: the top of the worktree, resolved on disk.
fn top_level(repository: &Repository, dir: &Path) -> String {
    let mut top = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    for _ in 0..repository.prefix.matches('/').count() {
        top.pop();
    }
    top.display().to_string()
}

/// What `rev-parse --git-common-dir` prints: the path the scenario gives it, or `.git` at the top.
fn common_dir(repository: &Repository) -> String {
    repository
        .yard
        .common_dir
        .clone()
        .unwrap_or_else(|| "../".repeat(repository.prefix.matches('/').count()) + ".git")
}

/// Answers a call in a repository, from the directory `dir` the call runs in.
pub(super) fn answer(
    call: YardCall,
    operands: &[&str],
    repository: &Repository,
    dir: &Path,
) -> Reply {
    match call {
        YardCall::TopLevel => Reply::ok(format!("{}\n", top_level(repository, dir))),
        YardCall::CommonDir => Reply::ok(format!("{}\n", common_dir(repository))),
        YardCall::Locate => Reply::ok(format!(
            "{}\n{}\n{}\n",
            top_level(repository, dir),
            common_dir(repository),
            super::stopped::git_path(repository, operands[0])
        )),
        YardCall::Ignored => {
            let ignored = repository
                .yard
                .ignored
                .iter()
                .any(|path| path == operands[0]);
            if ignored {
                Reply::ok("")
            } else {
                Reply::fail(1, "")
            }
        }
        YardCall::Config => match repository.config.get(operands[0]) {
            Some(value) => Reply::ok(format!("{value}\n")),
            None => Reply::fail(1, ""),
        },
        YardCall::Flag => match repository.config.get(operands[0]) {
            Some(value) => flag(operands[0], value),
            None => Reply::fail(1, ""),
        },
        YardCall::ObjectAt => match repository.yard.objects.get(operands[0]) {
            Some(object) => Reply::ok(format!("{object}\n")),
            None => Reply::fail(1, ""),
        },
        YardCall::Reflog => reflog(repository, operands[0]),
        YardCall::WorktreeList => Reply::ok(worktrees(repository, dir)),
        YardCall::ShowRef => {
            if local(repository, operands[0]).is_some() {
                Reply::ok("")
            } else {
                Reply::fail(1, "")
            }
        }
        YardCall::Upstream => match local(repository, operands[0]) {
            Some(branch) => {
                let upstream = repository.yard.upstreams.get(branch);
                Reply::ok(format!("{}\n", upstream.map_or("", String::as_str)))
            }
            None => Reply::ok(""),
        },
        YardCall::Added => added(repository, operands[0]),
        YardCall::IsAncestor => {
            let pair = format!("{} {}", operands[0], operands[1]);
            match repository.yard.ancestry.get(&pair) {
                Some(true) => Reply::ok(""),
                Some(false) => Reply::fail(1, ""),
                None => Reply::fail(
                    128,
                    format!("fatal: Not a valid commit name {}\n", operands[0]),
                ),
            }
        }
        YardCall::CommitOf => match commit_of(&repository.yard, operands[0]) {
            Some(commit) => Reply::ok(format!("{commit}\n")),
            None => Reply::fail(1, ""),
        },
    }
}

/// The full id of the commit `revision` names in `yard`: the one it scripts for it, or the
/// revision itself where it is a full commit id that an ancestry pair names.
fn commit_of(yard: &Yard, revision: &str) -> Option<String> {
    if let Some(commit) = yard.revisions.get(revision) {
        return Some(commit.clone());
    }
    let full = revision.len() == 40
        && revision
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let named = (yard.ancestry.keys()).any(|pair| pair.split(' ').any(|each| each == revision));
    (full && named).then(|| revision.to_owned())
}

/// The local branch `refs/heads/<branch>` names: the one checked out or one the scenario holds
/// beside it.
fn local<'a>(repository: &Repository, reference: &'a str) -> Option<&'a str> {
    reference
        .strip_prefix("refs/heads/")
        .filter(|branch| held(repository, branch))
}

/// Whether `branch` is a local branch of the repository: the one checked out or one the scenario
/// holds beside it.
fn held(repository: &Repository, branch: &str) -> bool {
    repository.branch.as_deref() == Some(branch)
        || repository.yard.branches.iter().any(|each| each == branch)
}

/// What `log --first-parent --diff-filter=A --format=%ct -- <path>` prints: the time of each
/// commit that added the path, newest first, each on a line; or git's error on a branch with no
/// commit yet.
fn added(repository: &Repository, path: &str) -> Reply {
    if repository.head.commit.is_none() {
        let branch = repository.branch.as_deref().unwrap_or_default();
        return Reply::fail(
            128,
            format!("fatal: your current branch '{branch}' does not have any commits yet\n"),
        );
    }
    let times = repository.yard.added.get(path).into_iter().flatten();
    Reply::ok(times.map(|at| at.to_string() + "\n").collect::<String>())
}

/// What `config --type=bool --get <name>` prints of `value`: `true` for `true`, `yes`, `on` in
/// any case and a number other than 0, `false` for `false`, `no`, `off`, 0 and the empty value,
/// and git's error for any other.
fn flag(name: &str, value: &str) -> Reply {
    let word = value.to_ascii_lowercase();
    let read = match word.as_str() {
        "true" | "yes" | "on" => Some(true),
        "" | "false" | "no" | "off" => Some(false),
        _ => word.parse::<i64>().ok().map(|number| number != 0),
    };
    match read {
        Some(read) => Reply::ok(format!("{read}\n")),
        None => Reply::fail(
            128,
            format!("fatal: bad boolean config value '{value}' for '{name}'\n"),
        ),
    }
}

/// What `reflog show --format=%gs <reference> --` prints: the subject of each entry of the
/// branch's reflog, newest first, or git's `bad revision` where the scenario gives none.
fn reflog(repository: &Repository, reference: &str) -> Reply {
    let subjects = reference
        .strip_prefix("refs/heads/")
        .and_then(|branch| repository.yard.reflogs.get(branch));
    match subjects {
        Some(subjects) => Reply::ok(
            subjects
                .iter()
                .flat_map(|subject| [subject.as_str(), "\n"])
                .collect::<String>(),
        ),
        None => Reply::fail(128, format!("fatal: bad revision '{reference}'\n")),
    }
}

/// What `worktree list --porcelain` prints: each worktree's path, HEAD and branch, each ended by
/// a blank line; where the scenario lists none, the worktree the call runs in.
fn worktrees(repository: &Repository, dir: &Path) -> String {
    let own = || Worktree {
        path: top_level(repository, dir),
        head: repository
            .head
            .commit
            .clone()
            .unwrap_or_else(|| "0".repeat(40)),
        branch: repository.branch.clone(),
    };
    let listed = if repository.yard.worktrees.is_empty() {
        vec![own()]
    } else {
        repository.yard.worktrees.clone()
    };
    let mut printed = String::new();
    for worktree in &listed {
        let _ = writeln!(
            printed,
            "worktree {}\nHEAD {}",
            worktree.path, worktree.head
        );
        match &worktree.branch {
            Some(branch) => {
                let _ = writeln!(printed, "branch refs/heads/{branch}");
            }
            None => printed.push_str("detached\n"),
        }
        printed.push('\n');
    }
    printed
}
