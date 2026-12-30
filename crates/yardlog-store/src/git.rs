//! What Yard Client asks of git, through `loft-ports`' runner: where the worktree's top is, which
//! branch it is on, where git keeps its own files for it and for the repository, whether it
//! ignores `.yard/`, who the person is, what its configuration gives a name and whether it sets
//! one to true, such as the `loft.yard` that turns Yard Client on, whether a revision holds a
//! path, which local branch a branch was cut from, which branch it tracks, whether its
//! configuration names a remote, whether a name names a local or a remote-tracking branch, the
//! commit checked out, the commits one commit reaches that
//! another does not, or how many, whether one commit holds another, when a path first reached the
//! branch, where the branch left a base, and the repository's worktrees with the branch each is
//! on. Nothing else in this crate runs git; nothing here fetches. Where the branch stands against
//! its base as git last fetched it is [`crate::base`]'s, from these answers.

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output};

use loft_ports::git::{
    Git, MergeBase, first_line, if_found, merge_base, outside_a_repository, succeeded, yes_or_no,
};
use yardlog::Time;
use yardlog::record::assembly::Commit;

use crate::YardStoreError;

/// The directory, under the worktree's own git directory, of Yard Log's locks, leases and
/// journals, as `git rev-parse --git-path` is given it.
pub const GIT_DIR_NAME: &str = "yard";
pub use loft_ports::git::{CURRENT_BRANCH, GIT_PATH, MERGE_BASE, TOP_LEVEL};
/// The repository's common directory, from the working directory.
pub const COMMON_DIR: [&str; 2] = ["rev-parse", "--git-common-dir"];
/// The top of the worktree, the common directory and Yard's directory under the worktree's own
/// git directory, one per line, in one call.
pub const LOCATE: [&str; 5] = [
    "rev-parse",
    "--show-toplevel",
    "--git-common-dir",
    "--git-path",
    GIT_DIR_NAME,
];
/// Whether git ignores a path, completed by it; exit 1 when it does not.
pub const CHECK_IGNORE: [&str; 2] = ["check-ignore", "-q"];
/// A name's value in git's configuration, from every scope; exit 1 when it is unset.
pub const CONFIG_GET: [&str; 2] = ["config", "--get"];
/// A name's value in git's configuration as git reads a boolean, `true` or `false`, from every
/// scope; exit 1 when it is unset, and 128 when git reads no boolean in it.
pub const CONFIG_BOOL: [&str; 3] = ["config", "--type=bool", "--get"];
/// The object a `<revision>:<path>` names; exit 1, with no message, when there is none.
pub const VERIFY: [&str; 3] = ["rev-parse", "-q", "--verify"];
/// The subject of each entry of a reference's reflog, newest first, completed by the reference
/// and `--`; exit 128, `bad revision`, for a reference with no reflog.
pub const REFLOG: [&str; 3] = ["reflog", "show", "--format=%gs"];
/// Each entry of a reference's reflog, newest first, as `<reference>@{<seconds>} <subject>`, when
/// it was written and its subject, completed by the reference and `--`; exit 128, `bad revision`,
/// for a reference with no reflog.
pub const REFLOG_TIMES: [&str; 4] = ["reflog", "show", "--date=unix", "--format=%gd %gs"];
/// Whether a full reference name exists, completed by it; exit 1 when it does not.
pub const SHOW_REF: [&str; 3] = ["show-ref", "--verify", "-q"];
/// The upstream of each local branch the reference completing it matches, short, one per line:
/// an empty line for a branch that tracks none, and nothing where no branch matches.
pub const UPSTREAM: [&str; 2] = ["for-each-ref", "--format=%(upstream:short)"];
/// The commit checked out; exit 1, with no message, before the first commit.
pub const HEAD_COMMIT: [&str; 4] = ["rev-parse", "-q", "--verify", "HEAD"];
/// The repository's worktrees, each as `worktree <path>`, `HEAD <commit>` and `branch <ref>` or
/// `detached`, ended by a blank line.
pub const WORKTREE_LIST: [&str; 3] = ["worktree", "list", "--porcelain"];
pub use crate::commits::COMMITS;
/// The committer time, in seconds, of each commit of the checked-out branch's first-parent chain
/// that added a path, newest first, completed by `--` and the path; a merge counts as adding what
/// its first parent lacked. Exit 128 before the first commit.
pub const ADDED: [&str; 4] = ["log", "--first-parent", "--diff-filter=A", "--format=%ct"];
/// How many commits a range gives, completed by the range.
pub const COUNT: [&str; 2] = ["rev-list", "--count"];
/// The start of git's messages for a range whose start names no commit it holds.
const UNKNOWN_RANGE: [&str; 2] = ["fatal: Invalid revision range", "fatal: ambiguous argument"];
/// The start of git's message for a log of a branch with no commit yet.
const UNBORN: &str = "fatal: your current branch";
/// Whether a commit is an ancestor of another, or the other itself, completed by the two; exit 1
/// when it is not, and 128 where git holds no commit of either name.
pub const IS_ANCESTOR: [&str; 2] = ["merge-base", "--is-ancestor"];
/// The starts of git's messages for a name it holds no commit of: a full commit id, and any other
/// name, such as a branch that does not exist or a short id.
const NOT_A_COMMIT: [&str; 2] = [
    "fatal: Not a valid commit name",
    "fatal: Not a valid object name",
];

mod branches;

pub use branches::{OpeningBase, REMOTE_BRANCHES, Tracking};

/// `.yard/` from the top of the worktree, as `check-ignore` is given it.
pub const YARD_PATHSPEC: &str = ":/.yard/";

/// The person, as git's configuration names them for the repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// A worktree of the repository: its top, and the branch it is on, none on a detached HEAD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub tree: PathBuf,
    pub branch: Option<String>,
}

/// Whether git would read `name` as an option rather than a revision, or it names nothing.
fn unnamed(name: &str) -> bool {
    name.is_empty() || name.starts_with('-')
}

/// Git, asked Yard Client's questions.
#[derive(Default)]
pub struct YardGit {
    git: Git,
}

impl YardGit {
    /// Runs the git command that `command` starts, with the arguments of each call added.
    pub fn from_command(command: impl Fn() -> Command + 'static) -> Self {
        Self {
            git: Git::from_command(command),
        }
    }

    fn run(&self, dir: &Path, call: &[&str]) -> Result<Output, YardStoreError> {
        let output = self.git.run(dir, call)?;
        if outside_a_repository(&output) {
            return Err(YardStoreError::NotARepository(dir.to_owned()));
        }
        Ok(output)
    }

    /// The first line a call printed, where it succeeded.
    fn line(&self, dir: &Path, call: &[&str]) -> Result<String, YardStoreError> {
        Ok(first_line(&succeeded(call, self.run(dir, call)?)?))
    }

    /// The first line a call printed, none where it exits 1, finding nothing.
    pub(crate) fn found(
        &self,
        dir: &Path,
        call: &[&str],
    ) -> Result<Option<String>, YardStoreError> {
        Ok(if_found(call, self.run(dir, call)?)?.map(|out| first_line(&out)))
    }

    /// Whether a call that answers with its exit code alone says yes (0) or no (1).
    fn yes(&self, dir: &Path, call: &[&str]) -> Result<bool, YardStoreError> {
        Ok(yes_or_no(call, self.run(dir, call)?)?)
    }

    /// The top of the worktree that holds `dir`.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn top_level(&self, dir: &Path) -> Result<PathBuf, YardStoreError> {
        let top = self.line(dir, &TOP_LEVEL)?;
        if top.is_empty() {
            return Err(YardStoreError::Answer {
                call: TOP_LEVEL.join(" "),
                answer: top,
            });
        }
        Ok(PathBuf::from(top))
    }

    /// The branch the worktree that holds `dir` is on, or none on a detached HEAD.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn branch(&self, dir: &Path) -> Result<Option<String>, YardStoreError> {
        let output = self.run(dir, &CURRENT_BRANCH)?;
        Ok(if_found(&CURRENT_BRANCH, output)?.map(|out| first_line(&out)))
    }

    /// In one call, the top of the worktree that holds `dir`, the repository's common directory,
    /// and `yard` under the worktree's own git directory, each as an absolute path.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn locate(&self, dir: &Path) -> Result<(PathBuf, PathBuf, PathBuf), YardStoreError> {
        let printed =
            String::from_utf8_lossy(&succeeded(&LOCATE, self.run(dir, &LOCATE)?)?).into_owned();
        let mut lines = printed.lines();
        let mut next = || lines.next().unwrap_or_default().to_owned();
        let (top, common, yard) = (next(), next(), next());
        if top.is_empty() || common.is_empty() || yard.is_empty() {
            return Err(YardStoreError::Answer {
                call: LOCATE.join(" "),
                answer: printed,
            });
        }
        Ok((PathBuf::from(top), from(dir, &common), from(dir, &yard)))
    }

    /// The path `name` under the worktree's own git directory, as an absolute path.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn git_path(&self, dir: &Path, name: &str) -> Result<PathBuf, YardStoreError> {
        let call: Vec<&str> = GIT_PATH.into_iter().chain([name]).collect();
        Ok(from(dir, &self.line(dir, &call)?))
    }

    /// Whether git ignores `.yard/` in the worktree that holds `dir`.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn ignores_yard(&self, dir: &Path) -> Result<bool, YardStoreError> {
        let call: Vec<&str> = CHECK_IGNORE.into_iter().chain([YARD_PATHSPEC]).collect();
        self.yes(dir, &call)
    }

    /// The person, by the `user.name` and `user.email` that git gives for the repository.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn person(&self, dir: &Path) -> Result<Person, YardStoreError> {
        Ok(Person {
            name: self.value(dir, "user.name")?,
            email: self.value(dir, "user.email")?,
        })
    }

    /// The value git's configuration gives `name` from `dir`, as it is written there, from every
    /// scope; none where it is unset. Outside a repository, git reads the person's and the
    /// system's configuration.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn value(&self, dir: &Path, name: &str) -> Result<Option<String>, YardStoreError> {
        let call: Vec<&str> = CONFIG_GET.into_iter().chain([name]).collect();
        let output = self.git.run(dir, &call)?;
        Ok(if_found(&call, output)?.map(|out| first_line(&out)))
    }

    /// Whether git's configuration sets `name` to true from `dir`, as git reads a boolean, from
    /// every scope; none where it is unset. Outside a repository, git reads the person's and the
    /// system's configuration.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or reads no boolean in the value.
    pub fn flag(&self, dir: &Path, name: &str) -> Result<Option<bool>, YardStoreError> {
        let call: Vec<&str> = CONFIG_BOOL.into_iter().chain([name]).collect();
        let output = self.git.run(dir, &call)?;
        Ok(if_found(&call, output)?.map(|out| first_line(&out) == "true"))
    }

    /// Whether `revision` holds `path`, a path from the top of the worktree; no for a revision
    /// that names nothing.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn holds(&self, dir: &Path, revision: &str, path: &str) -> Result<bool, YardStoreError> {
        if revision.is_empty() || revision.starts_with('-') {
            return Ok(false);
        }
        let object = format!("{revision}:{path}");
        let call: Vec<&str> = VERIFY.into_iter().chain([object.as_str()]).collect();
        self.yes(dir, &call)
    }

    /// The commit checked out in the worktree that holds `dir`, or none before the first commit.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn head(&self, dir: &Path) -> Result<Option<String>, YardStoreError> {
        self.found(dir, &HEAD_COMMIT)
    }

    /// The commits the head reaches that `from` does not, oldest first, or every commit it
    /// reaches where `from` is none; none where `from` names no commit git holds.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no log.
    pub fn commits(
        &self,
        dir: &Path,
        from: Option<&str>,
    ) -> Result<Option<Vec<Commit>>, YardStoreError> {
        self.log(dir, from, "HEAD")
    }

    /// The commits `to` reaches that `from` does not, oldest first, or every commit it reaches
    /// where `from` is none; none where either names no commit git holds.
    pub(crate) fn log(
        &self,
        dir: &Path,
        from: Option<&str>,
        to: &str,
    ) -> Result<Option<Vec<Commit>>, YardStoreError> {
        if from.is_some_and(unnamed) || unnamed(to) {
            return Ok(None);
        }
        let range = from.map_or_else(|| to.to_owned(), |from| format!("{from}..{to}"));
        let call: Vec<&str> = COMMITS.into_iter().chain([range.as_str()]).collect();
        let Some(printed) = self.over_range(dir, &call)? else {
            return Ok(None);
        };
        crate::commits::read(&printed)
            .map(Some)
            .map_err(|answer| YardStoreError::Answer {
                call: call.join(" "),
                answer,
            })
    }

    /// What a call over a range of commits printed; none where git says a revision of the range
    /// names no commit it holds.
    pub(crate) fn over_range(
        &self,
        dir: &Path,
        call: &[&str],
    ) -> Result<Option<Vec<u8>>, YardStoreError> {
        let output = self.run(dir, call)?;
        if output.status.code() == Some(128) {
            let message = String::from_utf8_lossy(&output.stderr);
            if UNKNOWN_RANGE.iter().any(|start| message.starts_with(start)) {
                return Ok(None);
            }
        }
        Ok(Some(succeeded(call, output)?))
    }

    /// When `path`, from the top of the worktree, first reached the branch checked out: the
    /// committer time of the oldest commit of its first-parent chain that added it, which is the
    /// merge that brought it from another branch. None where no such commit added it, or before
    /// the first commit.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no time.
    pub fn reached(&self, dir: &Path, path: &str) -> Result<Option<Time>, YardStoreError> {
        let call: Vec<&str> = ADDED.into_iter().chain(["--", path]).collect();
        let output = self.run(dir, &call)?;
        if output.status.code() == Some(128)
            && String::from_utf8_lossy(&output.stderr).starts_with(UNBORN)
        {
            return Ok(None);
        }
        let printed = String::from_utf8_lossy(&succeeded(&call, output)?).into_owned();
        let Some(oldest) = printed.lines().rfind(|line| !line.is_empty()) else {
            return Ok(None);
        };
        let at = oldest
            .parse()
            .ok()
            .and_then(|seconds| Time::from_unix_seconds(seconds).ok());
        at.map(Some).ok_or_else(|| YardStoreError::Answer {
            call: call.join(" "),
            answer: format!("`{oldest}` is no time in seconds"),
        })
    }

    /// The repository's worktrees, the main one first.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn worktrees(&self, dir: &Path) -> Result<Vec<Worktree>, YardStoreError> {
        let printed = succeeded(&WORKTREE_LIST, self.run(dir, &WORKTREE_LIST)?)?;
        let text = String::from_utf8_lossy(&printed);
        Ok(text
            .split("\n\n")
            .filter_map(|entry| {
                let mut lines = entry.lines();
                let path = lines.next()?.strip_prefix("worktree ")?;
                let branch = lines.find_map(|line| line.strip_prefix("branch refs/heads/"));
                Some(Worktree {
                    tree: PathBuf::from(path),
                    branch: branch.map(str::to_owned),
                })
            })
            .collect())
    }

    /// The full id of the commit where the worktree's head left the local branch `base`, never its
    /// remote-tracking branch: none where `base` names no local branch, or shares no history with
    /// the head.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn merge_base(&self, dir: &Path, base: &str) -> Result<Option<String>, YardStoreError> {
        self.merge_base_with(dir, &format!("refs/heads/{base}"))
    }

    /// The full id of the commit where the worktree's head left the full reference `reference`:
    /// none where it names no commit git holds, or shares no history with the head.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub(crate) fn merge_base_with(
        &self,
        dir: &Path,
        reference: &str,
    ) -> Result<Option<String>, YardStoreError> {
        Ok(match merge_base(&self.git, dir, reference)? {
            Some(MergeBase::Commit(commit)) => Some(commit),
            Some(MergeBase::Unrelated) | None => None,
        })
    }

    /// Whether the commit `of` holds the commit `commit`, as an ancestor or as itself; no where git
    /// holds no commit of either name, as of a merge not fetched yet or a branch that does not
    /// exist.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn holds_commit(&self, dir: &Path, commit: &str, of: &str) -> Result<bool, YardStoreError> {
        if unnamed(commit) || unnamed(of) {
            return Ok(false);
        }
        let call: Vec<&str> = IS_ANCESTOR.into_iter().chain([commit, of]).collect();
        let output = self.run(dir, &call)?;
        let said = String::from_utf8_lossy(&output.stderr);
        if output.status.code() == Some(128) && NOT_A_COMMIT.iter().any(|not| said.starts_with(not))
        {
            return Ok(false);
        }
        Ok(yes_or_no(&call, output)?)
    }
}

/// A path git printed from the directory `dir`, made absolute, with `.` and `..` resolved.
fn from(dir: &Path, printed: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for part in dir.join(printed).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            other => path.push(other),
        }
    }
    path
}

impl YardGit {
    /// The last modification times in Unix seconds of changed and untracked files.
    /// No path, content or previous state is needed by the page server.
    ///
    /// # Errors
    ///
    /// The worktree changed branches, the status failed or git exceeded its time budget.
    pub fn modified(&self, tree: &Path, branch: &str) -> std::io::Result<Vec<u64>> {
        use std::io::{Error, ErrorKind};
        use std::time::{Duration, UNIX_EPOCH};

        let call = [
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-ahead-behind",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ];
        let bytes = self.git.bounded(tree, &call, Duration::from_secs(2))?;
        let records = bytes.split(|&byte| byte == 0);
        let head = format!("# branch.head {branch}");
        if !records.clone().any(|line| line == head.as_bytes()) {
            return Err(Error::other("worktree changed branches"));
        }
        let mut times = Vec::new();
        for line in records {
            let Some(name) = status_path(line) else {
                continue;
            };
            let path = Path::new(name);
            if path.starts_with(".yard")
                || path.starts_with(".git")
                || !path.components().all(|c| matches!(c, Component::Normal(_)))
            {
                continue;
            }
            let meta = match tree.join(path).symlink_metadata() {
                Ok(meta) if !meta.is_dir() => meta,
                Ok(_) => continue,
                // A deleted child can have a file where its parent used to be.
                Err(error)
                    if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
                {
                    continue;
                }
                Err(error) => return Err(error),
            };
            if let Ok(elapsed) = meta.modified()?.duration_since(UNIX_EPOCH) {
                times.push(elapsed.as_secs());
            }
        }
        Ok(times)
    }
}

/// With renames off, the path follows one, eight or ten space-separated fields.
/// A removed file has no timestamp, even if a directory now stands in its place.
fn status_path(line: &[u8]) -> Option<&std::ffi::OsStr> {
    let fields = match line.first()? {
        b'?' => 1,
        b'1' => 8,
        b'u' => 10,
        _ => return None,
    };
    let path = line.splitn(fields + 1, |&byte| byte == b' ').nth(fields)?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        Some(std::ffi::OsStr::from_bytes(path))
    }
    #[cfg(not(unix))]
    std::str::from_utf8(path).ok().map(std::ffi::OsStr::new)
}

#[cfg(all(test, unix))]
#[test]
fn status_paths_keep_even_non_utf8_names() {
    use std::os::unix::ffi::OsStrExt as _;
    let path = Path::new(status_path(b"? name-\xff").unwrap());
    assert_eq!(path.as_os_str().as_bytes(), b"name-\xff");
}
