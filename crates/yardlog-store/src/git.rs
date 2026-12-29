//! What Yard Client asks of git, through `loft-ports`' runner: where the worktree's top is, which
//! branch it is on, where git keeps its own files for it and for the repository, whether it
//! ignores `.yard/`, who the person is, what its configuration gives a name and whether it sets
//! one to true, such as the `loft.yard` that turns Yard Client on, whether a revision holds a Yard
//! Log, which local branch a branch was cut from, which branch it tracks, whether its
//! configuration names a remote, the commit checked out, the commits made since another, with
//! which commit a Yard Log reached a branch, and whether it came with another branch than its own.
//! Nothing else in this crate runs git.

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output};

use loft_ports::git::{Git, first_line, if_found, outside_a_repository, succeeded, yes_or_no};
use yardlog::record::assembly::Commit;
use yardlog::record::keys::YardLogKey;

use crate::YardStoreError;
use crate::ancestry::{arrival, goes_on_from, merged};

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
/// and the path; exit 1 when it does not or the revision has no such path, and 128, `unable to
/// resolve revision`, for a revision that names no commit.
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
pub use crate::ancestry::{Arrival, BROUGHT, CHAIN, SECOND_PARENT, VERIFY};
pub use crate::commits::COMMITS;
/// The start of git's messages for a range whose start names no commit it holds.
const UNKNOWN_RANGE: [&str; 2] = ["fatal: Invalid revision range", "fatal: ambiguous argument"];
/// The start of the message of git's `grep` for a revision that names no commit.
const UNKNOWN_REVISION: &str = "fatal: unable to resolve revision";

/// The subject git gives the reflog entry that created a branch, before what it was created from.
const CREATED_FROM: &str = "branch: Created from ";
/// The start of git's message for a reference that has no reflog, as of an unborn branch, for a
/// log of `HEAD` on a branch with no commit yet, and for a [`CHAIN`] of what names no commit.
const BAD_REVISION: &str = "fatal: bad revision";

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
    /// The root's path as git is given it: from the top of the worktree, whichever directory the
    /// call runs in.
    fn pathspec(&self) -> String {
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
        if revision.is_empty() || revision.starts_with('-') {
            return Ok(false);
        }
        let (key, path) = (root.key.to_string(), root.pathspec());
        let call: Vec<&str> = HOLDS
            .into_iter()
            .chain([key.as_str(), revision, "--", path.as_str()])
            .collect();
        let output = self.run(dir, &call)?;
        if said(&output, UNKNOWN_REVISION) {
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
        if from.is_some_and(|from| from.is_empty() || from.starts_with('-')) {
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

    /// The commit that brought the Yard Log whose root is `root` to `revision`, which holds it
    /// ([`Self::holds`]), and when it was committed: the latest of its first-parent chain, so that a
    /// merge reverted and made again counts as the later one. None where no commit brought it,
    /// before the first commit, or for a revision that would read as an option.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no commit and
    /// time.
    pub fn reached(
        &self,
        dir: &Path,
        revision: &str,
        root: &RootFile,
    ) -> Result<Option<Arrival>, YardStoreError> {
        if revision.is_empty() || revision.starts_with('-') {
            return Ok(None);
        }
        let (key, path) = (format!("-S{}", root.key), root.pathspec());
        let call: Vec<&str> = BROUGHT
            .into_iter()
            .chain([key.as_str(), revision, "--", path.as_str()])
            .collect();
        let output = self.run(dir, &call)?;
        if said(&output, BAD_REVISION) {
            return Ok(None);
        }
        let printed = first_line(&succeeded(&call, output)?);
        if printed.is_empty() {
            return Ok(None);
        }
        arrival(&printed)
            .map(Some)
            .ok_or_else(|| YardStoreError::Answer {
                call: call.join(" "),
                answer: format!("`{printed}` is no commit and time in seconds"),
            })
    }

    /// Whether the Yard Log whose root is `root`, which `base` holds ([`Self::holds`]), came there
    /// with another branch than its own, the local branch `branch`, as with one cut from it and
    /// merged first: a merge commit brought it in, `branch` holds a commit that `base` does not, and
    /// no merge commit of `base`'s first-parent chain merged the latest commit of `branch`'s own that
    /// `base` holds, as `branch`'s own merge would have. No where a commit with one parent brought
    /// it in, as a squash makes, or `branch` is no local branch, since neither tells whose commits
    /// came.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no commit and
    /// time.
    pub fn came_with_another(
        &self,
        dir: &Path,
        base: &str,
        branch: &str,
        root: &RootFile,
    ) -> Result<bool, YardStoreError> {
        let own = self.chain(dir, base, &format!("refs/heads/{branch}"))?;
        let Some(own) = own.filter(|own| !own.is_empty()) else {
            return Ok(false);
        };
        if let Some(latest) = goes_on_from(&own)
            && let Some(since) = self.chain(dir, latest, base)?
            && merged(&since, latest)
        {
            return Ok(false);
        }
        let Some(arrival) = self.reached(dir, base, root)? else {
            return Ok(false);
        };
        let second = [arrival.commit.as_str(), SECOND_PARENT].concat();
        let call: Vec<&str> = VERIFY.into_iter().chain([second.as_str()]).collect();
        self.yes(dir, &call)
    }

    /// What [`CHAIN`] prints of the commits of `revision`'s first-parent chain that `other` does not
    /// reach; none where either names no commit.
    fn chain(
        &self,
        dir: &Path,
        other: &str,
        revision: &str,
    ) -> Result<Option<String>, YardStoreError> {
        let range = format!("{other}..{revision}");
        let call: Vec<&str> = CHAIN.into_iter().chain([range.as_str(), "--"]).collect();
        let output = self.run(dir, &call)?;
        if said(&output, BAD_REVISION) {
            return Ok(None);
        }
        let printed = succeeded(&call, output)?;
        Ok(Some(String::from_utf8_lossy(&printed).into_owned()))
    }

    /// The local branch that `branch` was created from, as the oldest entry of its reflog names
    /// it; none where that entry names no other local branch, such as `HEAD` or a commit, or
    /// where the branch has no reflog.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn cut_from(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        let reference = format!("refs/heads/{branch}");
        let call: Vec<&str> = REFLOG
            .into_iter()
            .chain([reference.as_str(), "--"])
            .collect();
        let output = self.run(dir, &call)?;
        if said(&output, BAD_REVISION) {
            return Ok(None);
        }
        let subjects = String::from_utf8_lossy(&succeeded(&call, output)?).into_owned();
        let from = subjects
            .lines()
            .next_back()
            .and_then(|oldest| oldest.strip_prefix(CREATED_FROM))
            .filter(|from| !from.is_empty() && !from.starts_with('-') && *from != branch);
        let Some(from) = from else {
            return Ok(None);
        };
        let local = format!("refs/heads/{from}");
        let call: Vec<&str> = SHOW_REF.into_iter().chain([local.as_str()]).collect();
        Ok(self.yes(dir, &call)?.then(|| from.to_owned()))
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
