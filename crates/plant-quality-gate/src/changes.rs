//! The paths a branch changed since its merge base with the base branch: those its commits
//! changed, those the working tree changes and no commit holds yet, and new files git does not
//! ignore, each from the repository's top directory, a renamed file by both of its paths.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use loft_ports::PortError;
use loft_ports::git::{
    Git, MergeBase, NOT_A_REPOSITORY, TOP_LEVEL, first_line, merge_base, succeeded,
};

/// Why the changed paths cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The directory lies outside any repository.
    NoRepository,
    /// The base names no commit.
    UnknownBase(String),
    /// The base and `HEAD` share no history.
    NoCommonAncestor(String),
    /// git failed in a way the gate does not anticipate, as the port reports it.
    Git(String),
}

impl From<PortError> for Refusal {
    /// The refusal of a git that cannot run or fails, or that runs outside any repository.
    fn from(error: PortError) -> Self {
        match &error {
            PortError::Git { message, .. } if message.contains(NOT_A_REPOSITORY) => {
                Self::NoRepository
            }
            _ => Self::Git(error.to_string()),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRepository => {
                write!(f, "the quality gate needs a repository; run it inside one")
            }
            Self::UnknownBase(base) => write!(f, "the base `{base}` names no commit"),
            Self::NoCommonAncestor(base) => {
                write!(f, "the base `{base}` shares no history with HEAD")
            }
            Self::Git(message) => f.write_str(message),
        }
    }
}

/// What one git call in `dir` printed, or a refusal for a git that cannot run or fails, or a
/// directory outside any repository.
fn call(git: &Git, dir: &Path, args: &[&str]) -> Result<Vec<u8>, Refusal> {
    Ok(succeeded(args, git.run(dir, args)?)?)
}

/// The repository's top directory, from `dir`.
///
/// # Errors
///
/// `dir` lies outside any repository, or git fails.
pub fn top_level(git: &Git, dir: &Path) -> Result<PathBuf, Refusal> {
    Ok(PathBuf::from(first_line(&call(git, dir, &TOP_LEVEL)?)))
}

/// The paths the branch at `root` changed since its merge base with `base`, sorted.
///
/// # Errors
///
/// The merge base cannot be read, or git fails.
pub fn changed_paths(git: &Git, root: &Path, base: &str) -> Result<BTreeSet<String>, Refusal> {
    let commit = match merge_base(git, root, base)? {
        Some(MergeBase::Commit(commit)) => commit,
        Some(MergeBase::Unrelated) => return Err(Refusal::NoCommonAncestor(base.to_owned())),
        None => return Err(Refusal::UnknownBase(base.to_owned())),
    };
    let committed = call(
        git,
        root,
        &["diff", "--name-only", "--no-renames", "-z", &commit, "HEAD"],
    )?;
    let status = call(
        git,
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?;
    let mut paths: BTreeSet<String> = records(&committed).collect();
    paths.extend(status_paths(&status));
    Ok(paths)
}

/// The NUL-ended records of `stdout`.
fn records(stdout: &[u8]) -> impl Iterator<Item = String> + '_ {
    stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| String::from_utf8_lossy(record).into_owned())
}

/// The paths of porcelain v1 `-z` status records: each entry's path, and a rename's or a copy's
/// original path, which follows it as a record of its own.
fn status_paths(stdout: &[u8]) -> Vec<String> {
    let mut paths = Vec::new();
    let mut records = records(stdout);
    while let Some(record) = records.next() {
        let Some((code, path)) = record.split_at_checked(3) else {
            continue;
        };
        paths.push(path.to_owned());
        if code.contains(['R', 'C']) {
            paths.extend(records.next());
        }
    }
    paths
}
