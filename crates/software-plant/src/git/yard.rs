//! The calls with which Yard Client finds Yard Log of a worktree, as the git simulator scripts
//! them: the top of the worktree, the repository's common directory, whether git ignores a
//! path, a name of git's configuration, whether a path of a revision holds a text, a branch's
//! reflog, whether a branch is local and the branch it tracks, the repository's worktrees
//! ([`worktrees`]), the latest commit of a revision that brought a text into a path, and whose
//! commits came to a branch ([`ancestry`]).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::ancestry::{self, Ancestry, AncestryCall, from_top};
use super::index;
use super::place::top_level;
use super::worktrees::{self, Worktree};
use super::{GitScenario, NOT_A_REPOSITORY, Reply, Repository};

/// The calls of Yard Client's store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum YardCall {
    /// Porcelain v2 with branch headers, untracked files and no renames.
    Status,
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
    /// `git grep -q -F -e <text> <revision> -- <path>`
    Holds,
    /// `git reflog show --format=%gs refs/heads/<branch> --`
    Reflog,
    /// `git show-ref --verify -q refs/heads/<branch>`
    ShowRef,
    /// `git for-each-ref --format=%(upstream:short) refs/heads/<branch>`
    Upstream,
    /// `git worktree list --porcelain`
    WorktreeList,
    /// `git for-each-ref --format=%(refname) %(objectname)`
    Tips,
    /// `git -c log.diffMerges=separate log -1 --first-parent -m --root --no-follow
    /// --no-show-signature --no-textconv --diff-filter=AM --format=%H %ct %P -S<text> <revision>
    /// -- <path>`
    Brought,
    /// A call that reads how commits descend from each other.
    Ancestry(AncestryCall),
}

/// What a repository holds for Yard Client's calls.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Yard {
    /// Hold a porcelain v2 status open until its caller stops it.
    #[serde(default)]
    pub stalled_status: bool,
    /// What `--git-common-dir` prints; the `.git` that `--git-path` is under when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common_dir: Option<String>,
    /// The paths git ignores, each as `check-ignore` is given it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<String>,
    /// The text of each file a revision holds, by its `<revision>:<path>`, which the branch check
    /// is shown too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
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
    /// The id and the time in seconds of the latest commit of a branch's first-parent chain that
    /// brought a text into a path, by `<branch>:<path>:<text>`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub brought: BTreeMap<String, (String, u64)>,
    /// How the repository's commits descend from each other.
    #[serde(default, skip_serializing_if = "Ancestry::is_empty")]
    pub ancestry: Ancestry,
}

impl Yard {
    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl GitScenario {
    /// A porcelain v2 status never answers, as when git blocks opening its index.
    #[must_use]
    pub fn stalling_status(mut self) -> Self {
        self.repository_mut().yard.stalled_status = true;
        self
    }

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

    /// The same repository, in which `revision` holds the file `path`, whose text is `text`. A
    /// search of `HEAD` asks also of the branch checked out, and asks for a commit checked out, as
    /// `committed` scripts it.
    #[must_use]
    pub fn holding(mut self, revision: &str, path: &str, text: &str) -> Self {
        self.repository_mut()
            .yard
            .files
            .insert(format!("{revision}:{path}"), text.to_owned());
        self
    }
}

/// The call the arguments make and its operand, after any `-C` pairs were taken off.
pub(super) fn parse<'a>(rest: &[&'a str]) -> Option<(YardCall, Vec<&'a str>)> {
    match rest {
        [
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-ahead-behind",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ] => Some((YardCall::Status, vec![])),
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
        ["grep", "-q", "-F", "-e", text, revision, "--", path] => {
            Some((YardCall::Holds, vec![*text, *revision, from_top(path)?]))
        }
        ["reflog", "show", "--format=%gs", reference, "--"] => {
            Some((YardCall::Reflog, vec![*reference]))
        }
        ["show-ref", "--verify", "-q", reference] => Some((YardCall::ShowRef, vec![*reference])),
        ["for-each-ref", "--format=%(upstream:short)", reference] => {
            Some((YardCall::Upstream, vec![*reference]))
        }
        ["worktree", "list", "--porcelain"] => Some((YardCall::WorktreeList, vec![])),
        ["for-each-ref", "--format=%(refname) %(objectname)"] => Some((YardCall::Tips, vec![])),
        [
            "-c",
            "log.diffMerges=separate",
            "log",
            "-1",
            "--first-parent",
            "-m",
            "--root",
            "--no-follow",
            "--no-show-signature",
            "--no-textconv",
            "--diff-filter=AM",
            "--format=%H %ct %P",
            searched,
            revision,
            "--",
            path,
        ] => {
            let text = searched.strip_prefix("-S")?;
            Some((YardCall::Brought, vec![text, *revision, from_top(path)?]))
        }
        _ => ancestry::parse(rest).map(|(call, operands)| (YardCall::Ancestry(call), operands)),
    }
}

/// Answers a call outside any repository: git reads its configuration there too.
pub(super) fn outside(call: YardCall) -> Reply {
    match call {
        YardCall::Config | YardCall::Flag => Reply::fail(1, ""),
        _ => Reply::fail(128, NOT_A_REPOSITORY),
    }
}

/// The branch the worktree that holds `dir` is on.
pub(super) fn branch<'a>(repository: &'a Repository, dir: &Path) -> Option<&'a str> {
    worktrees::branch(repository, &repository.yard.worktrees, dir)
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
        YardCall::Status if repository.yard.stalled_status => loop {
            std::thread::park();
        },
        YardCall::Status => index::status(repository, &repository.yard.ignored),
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
        YardCall::Holds => holds(repository, operands[0], operands[1], operands[2]),
        YardCall::Reflog => reflog(repository, operands[0]),
        YardCall::WorktreeList => Reply::ok(worktrees::listed(
            repository,
            &repository.yard.worktrees,
            dir,
        )),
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
        YardCall::Tips => Reply::ok(tips(repository)),
        YardCall::Brought => brought(repository, operands[0], operands[1], operands[2]),
        YardCall::Ancestry(call) => {
            let ancestry = &repository.yard.ancestry;
            ancestry::answer(call, operands, ancestry, |revision| {
                placed(repository, revision)
            })
        }
    }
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

/// What `for-each-ref --format=%(refname) %(objectname)` prints: a line for each branch the
/// scenario gives a tip, a local one or the remote's one tracks, sorted by its full name.
fn tips(repository: &Repository) -> String {
    let yard = &repository.yard;
    let full = |name: &str| {
        let is_tracked = yard.upstreams.values().any(|upstream| upstream == name);
        let kind = match held(repository, name) {
            true => "heads",
            false if is_tracked => "remotes",
            false => return None,
        };
        Some(format!("refs/{kind}/{name}"))
    };
    let tips = yard.ancestry.tips.iter();
    let mut lines: Vec<String> = tips
        .filter_map(|(name, tip)| Some(format!("{} {tip}\n", full(name)?)))
        .collect();
    lines.sort_unstable();
    lines.concat()
}

/// The branch whose commits `revision` names: a local branch, the upstream one tracks, a revision
/// the scenario says holds a path or brought one, or for `HEAD` the branch checked out, empty where
/// it is detached. None for one the repository does not hold, and for `HEAD` and the branch checked
/// out before its first commit, whatever the scenario says it holds, as git has none of its
/// commits.
fn named<'a>(repository: &'a Repository, revision: &'a str) -> Option<&'a str> {
    let born = repository.head.commit.is_some();
    if revision == "HEAD" {
        return born.then(|| repository.branch.as_deref().unwrap_or_default());
    }
    if !born && repository.branch.as_deref() == Some(revision) {
        return None;
    }
    let yard = &repository.yard;
    let of_revision = format!("{revision}:");
    let known = held(repository, revision)
        || yard.upstreams.values().any(|upstream| upstream == revision)
        || yard.files.keys().any(|key| key.starts_with(&of_revision))
        || yard.brought.keys().any(|key| key.starts_with(&of_revision));
    known.then_some(revision)
}

/// The name the scenario gives `revision` its commit under: a local branch's own for
/// `refs/heads/<branch>`, what [`named`] gives for any other revision, and a commit or a tip that
/// the scenario's ancestry gives for itself. None for one that names no commit.
fn placed<'a>(repository: &'a Repository, revision: &'a str) -> Option<&'a str> {
    if revision.starts_with("refs/heads/") {
        return local(repository, revision).and_then(|branch| named(repository, branch));
    }
    let known = repository.yard.ancestry.knows(revision);
    named(repository, revision).or(known.then_some(revision))
}

/// What the `grep` of [`YardCall::Holds`] answers: whether the file at the path of the revision, or
/// of the branch it names, or of `HEAD` for the branch checked out, holds the text; or git's error
/// for a revision that names no commit, a full commit id's its own.
fn holds(repository: &Repository, text: &str, revision: &str, path: &str) -> Reply {
    let Some(branch) = placed(repository, revision) else {
        let message = if ancestry::full_id(revision) {
            format!("fatal: unable to parse object: {revision}\n")
        } else {
            format!("fatal: unable to resolve revision: {revision}\n")
        };
        return Reply::fail(128, message);
    };
    let files = &repository.yard.files;
    let checked_out = repository.branch.as_deref() == Some(branch);
    let mut held = [revision, branch]
        .into_iter()
        .chain(checked_out.then_some("HEAD"));
    match held.find_map(|revision| files.get(&format!("{revision}:{path}"))) {
        Some(file) if file.contains(text) => Reply::ok(""),
        _ => Reply::fail(1, ""),
    }
}

/// What the `log` of [`YardCall::Brought`] prints: the id, the time and the parents of the latest
/// commit of the revision that brought the text into the path, on a line, or nothing where none
/// did; or git's error for a revision that names no commit, a full commit id's its own.
fn brought(repository: &Repository, text: &str, revision: &str, path: &str) -> Reply {
    let Some(branch) = placed(repository, revision) else {
        let message = if ancestry::full_id(revision) {
            format!("fatal: bad object {revision}\n")
        } else {
            format!("fatal: bad revision '{revision}'\n")
        };
        return Reply::fail(128, message);
    };
    let yard = &repository.yard;
    let Some((id, at)) = yard.brought.get(&format!("{branch}:{path}:{text}")) else {
        return Reply::ok("");
    };
    let parents = yard.ancestry.parents(id).join(" ");
    Reply::ok(format!("{id} {at} {parents}\n"))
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
