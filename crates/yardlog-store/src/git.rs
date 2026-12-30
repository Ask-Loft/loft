//! What Yard Client asks of git, through `loft-ports`' runner: where the worktree's top is, which
//! branch it is on, where git keeps its own files for it and for the repository, whether it
//! ignores `.yard/`, who the person is, what its configuration gives a name and whether it sets
//! one to true, such as the `loft.yard` that turns Yard Client on, whether a revision holds a Yard
//! Log, which local branch a branch was cut from, which branch it tracks, whether its
//! configuration names a remote, the commit checked out and the commits made since another. How a
//! Yard Log reached a branch, and whose commits came with it, it asks in [`crate::ancestry`], and
//! which worktrees the repository has in [`crate::worktrees`]. Nothing else in this crate runs git.

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output};

use loft_ports::git::{Git, first_line, if_found, outside_a_repository, succeeded, yes_or_no};
use yardlog::codec::ROOT;
use yardlog::record::assembly::Commit;
use yardlog::record::keys::YardLogKey;

use crate::{YARD, YardStoreError};

/// The directory, under the worktree's own git directory, of Yard Log's locks, leases and
/// journals, as `git rev-parse --git-path` is given it.
pub const GIT_DIR_NAME: &str = "yard";
pub use loft_ports::git::{CURRENT_BRANCH, GIT_PATH, TOP_LEVEL};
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
/// Whether the file at a path of a revision holds a text, completed by the text, the revision, `--`
/// and the path; exit 1 when it does not or the revision has no such path, and 128 for a revision
/// that names no commit git holds: `unable to resolve revision`, or for a full commit id `unable to
/// parse object`.
pub const HOLDS: [&str; 4] = ["grep", "-q", "-F", "-e"];
/// The subject of each entry of a reference's reflog, newest first, completed by the reference
/// and `--`; exit 128, `bad revision`, for a reference with no reflog.
pub const REFLOG: [&str; 3] = ["reflog", "show", "--format=%gs"];
/// Whether a full reference name exists, completed by it; exit 1 when it does not.
pub const SHOW_REF: [&str; 3] = ["show-ref", "--verify", "-q"];
/// The upstream of each local branch the reference completing it matches, short, one per line:
/// an empty line for a branch that tracks none, and nothing where no branch matches.
pub const UPSTREAM: [&str; 2] = ["for-each-ref", "--format=%(upstream:short)"];
/// The commit checked out; exit 1, with no message, before the first commit.
pub const HEAD_COMMIT: [&str; 4] = ["rev-parse", "-q", "--verify", "HEAD"];
pub use crate::commits::COMMITS;
/// The start of git's messages for a range whose start names no commit it holds.
const UNKNOWN_RANGE: [&str; 2] = ["fatal: Invalid revision range", "fatal: ambiguous argument"];
/// The starts of the messages of git's `grep` for a revision that names no commit it holds: a name,
/// and a full commit id, which git looks up as an object.
const UNKNOWN_REVISION: [&str; 2] = [
    "fatal: unable to resolve revision",
    "fatal: unable to parse object",
];

/// The subject git gives the reflog entry that created a branch, before what it was created from.
pub(crate) const CREATED_FROM: &str = "branch: Created from ";
/// The start of git's message for a reference that has no reflog, as of an unborn branch, for a
/// log of `HEAD` on a branch with no commit yet, and for a [`crate::ancestry::CHAIN`] of what names
/// no commit.
pub(crate) const BAD_REVISION: &str = "fatal: bad revision";

/// `.yard/` from the top of the worktree, as `check-ignore` is given it.
pub const YARD_PATHSPEC: &str = ":/.yard/";

/// Yard Log's root as a revision holds it: its path from the top of the worktree, and Yard Log's
/// key. The path alone does not tell one Yard Log from another, as a branch may take the name of
/// an earlier one; the key does, which a root gives as its own or, where a merge joined two Yard
/// Logs of one branch, among those merged into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootFile {
    pub path: String,
    pub key: YardLogKey,
}

impl RootFile {
    /// The root of the Yard Log of `branch` with `key`.
    #[must_use]
    pub fn of(branch: &str, key: YardLogKey) -> Self {
        Self {
            path: format!("{YARD}/{branch}/{ROOT}"),
            key,
        }
    }

    /// The root's path as git is given it: from the top of the worktree, whichever directory the
    /// call runs in.
    pub(crate) fn pathspec(&self) -> String {
        format!(":/{}", self.path)
    }
}

/// The person, as git's configuration names them for the repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    pub name: Option<String>,
    pub email: Option<String>,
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

    /// What git answers to `call` in `dir`, which must be in a repository.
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

    /// All a call printed, where it succeeded.
    pub(crate) fn printed(&self, dir: &Path, call: &[&str]) -> Result<String, YardStoreError> {
        let printed = succeeded(call, self.run(dir, call)?)?;
        Ok(String::from_utf8_lossy(&printed).into_owned())
    }

    /// What a call that reads revisions printed; none where git's message starts with one of
    /// `unknown`, as for a revision that names no commit, or where the call found nothing, exit 1.
    pub(crate) fn told(
        &self,
        dir: &Path,
        call: &[&str],
        unknown: &[&str],
    ) -> Result<Option<String>, YardStoreError> {
        let output = self.run(dir, call)?;
        if unknown.iter().any(|start| said(&output, start)) {
            return Ok(None);
        }
        let printed = if_found(call, output)?;
        Ok(printed.map(|out| String::from_utf8_lossy(&out).into_owned()))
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
        let printed = self.printed(dir, &LOCATE)?;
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

    /// Whether `revision` holds the Yard Log whose root is `root`; no where it holds another at that
    /// path, and for a revision that names nothing.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn holds(
        &self,
        dir: &Path,
        revision: &str,
        root: &RootFile,
    ) -> Result<bool, YardStoreError> {
        if no_revision(revision) {
            return Ok(false);
        }
        let (key, path) = (root.key.to_string(), root.pathspec());
        let call: Vec<&str> = HOLDS
            .into_iter()
            .chain([key.as_str(), revision, "--", path.as_str()])
            .collect();
        let output = self.run(dir, &call)?;
        if UNKNOWN_REVISION.iter().any(|start| said(&output, start)) {
            return Ok(false);
        }
        Ok(yes_or_no(&call, output)?)
    }

    /// The commit checked out in the worktree that holds `dir`, or none before the first commit.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn head(&self, dir: &Path) -> Result<Option<String>, YardStoreError> {
        let output = self.run(dir, &HEAD_COMMIT)?;
        Ok(if_found(&HEAD_COMMIT, output)?.map(|out| first_line(&out)))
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
        if from.is_some_and(no_revision) {
            return Ok(None);
        }
        let range = from.map_or_else(|| "HEAD".to_owned(), |from| format!("{from}..HEAD"));
        let call: Vec<&str> = COMMITS.into_iter().chain([range.as_str()]).collect();
        let output = self.run(dir, &call)?;
        if UNKNOWN_RANGE.iter().any(|start| said(&output, start)) {
            return Ok(None);
        }
        let printed = succeeded(&call, output)?;
        crate::commits::read(&printed)
            .map(Some)
            .map_err(|answer| YardStoreError::Answer {
                call: call.join(" "),
                answer,
            })
    }

    /// The local branch that `branch` was created from, as the oldest entry of its reflog names
    /// it; none where that entry names no other local branch, such as `HEAD` or a commit, or
    /// where the branch has no reflog.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn cut_from(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        let moves = self.moves(dir, &format!("refs/heads/{branch}"))?;
        let from = (moves.last()).and_then(|oldest| oldest.strip_prefix(CREATED_FROM));
        let Some(from) = from.filter(|from| !no_revision(from) && *from != branch) else {
            return Ok(None);
        };
        let local = format!("refs/heads/{from}");
        let call: Vec<&str> = SHOW_REF.into_iter().chain([local.as_str()]).collect();
        Ok(self.yes(dir, &call)?.then(|| from.to_owned()))
    }

    /// What moved the local branch named in full `reference` to each commit it was at, newest first,
    /// in the words of its reflog; none where it has none.
    pub(crate) fn moves(&self, dir: &Path, reference: &str) -> Result<Vec<String>, YardStoreError> {
        let call: Vec<&str> = REFLOG.into_iter().chain([reference, "--"]).collect();
        let subjects = self.told(dir, &call, &[BAD_REVISION])?.unwrap_or_default();
        Ok(subjects.lines().map(str::to_owned).collect())
    }

    /// The branch that the local branch `branch` tracks as its upstream, short as git names it,
    /// such as `origin/develop` for a remote's branch or `main` for a local one; none where it
    /// tracks none or is no local branch. `for-each-ref` also matches the branches below
    /// `branch`, which git lets exist only where `branch` itself does not.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn upstream(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        let reference = format!("refs/heads/{branch}");
        let call: Vec<&str> = UPSTREAM.into_iter().chain([reference.as_str()]).collect();
        let upstream = self.line(dir, &call)?;
        Ok((!upstream.is_empty()).then_some(upstream))
    }

    /// Whether git's configuration names `name` as a remote, by the address it gives it.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn is_remote(&self, dir: &Path, name: &str) -> Result<bool, YardStoreError> {
        Ok(self.value(dir, &format!("remote.{name}.url"))?.is_some())
    }
}

/// Whether `revision` is empty or would read as an option, so that git is never asked of it.
pub(crate) fn no_revision(revision: &str) -> bool {
    revision.is_empty() || revision.starts_with('-')
}

/// Whether a call failed as git does for what it cannot find, exit 128, its message starting with
/// `start`.
fn said(output: &Output, start: &str) -> bool {
    output.status.code() == Some(128) && String::from_utf8_lossy(&output.stderr).starts_with(start)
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
