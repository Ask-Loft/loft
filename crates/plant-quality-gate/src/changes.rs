//! The paths a branch changed since its merge base with the base branch: those its commits
//! changed, those the working tree changes and no commit holds yet, and new files git does not
//! ignore, each from the repository's top directory, a renamed file by both of its paths.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use loft_ports::git::{Git, outside_a_repository};

/// Why the changed paths cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The directory lies outside any repository.
    NoRepository,
    /// The base names no commit.
    UnknownBase(String),
    /// The base and `HEAD` share no history.
    NoCommonAncestor(String),
    /// git failed in a way the gate does not anticipate.
    Git(String),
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
            Self::Git(message) => write!(f, "git failed: {message}"),
        }
    }
}

/// Runs one git call in `dir`, giving its output, or a refusal for a git that cannot run or a
/// directory outside any repository.
fn call(git: &Git, dir: &Path, args: &[&str]) -> Result<std::process::Output, Refusal> {
    let output = git
        .run(dir, args)
        .map_err(|error| Refusal::Git(error.to_string()))?;
    if outside_a_repository(&output) {
        return Err(Refusal::NoRepository);
    }
    Ok(output)
}

/// What git printed on standard error, trimmed.
fn message(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// The repository's top directory, from `dir`.
///
/// # Errors
///
/// `dir` lies outside any repository, or git fails.
pub fn top_level(git: &Git, dir: &Path) -> Result<PathBuf, Refusal> {
    let output = call(git, dir, &["rev-parse", "--show-toplevel"])?;
    if !output.status.success() {
        return Err(Refusal::Git(message(&output)));
    }
    Ok(PathBuf::from(
        String::from_utf8_lossy(&output.stdout).trim_end(),
    ))
}

/// The commit at which HEAD left `base`.
fn merge_base(git: &Git, root: &Path, base: &str) -> Result<String, Refusal> {
    let output = call(git, root, &["merge-base", "HEAD", base])?;
    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned()),
        Some(1) => Err(Refusal::NoCommonAncestor(base.to_owned())),
        _ if message(&output).contains("Not a valid object name") => {
            Err(Refusal::UnknownBase(base.to_owned()))
        }
        _ => Err(Refusal::Git(message(&output))),
    }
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
        let (code, path) = record.split_at(record.len().min(3));
        paths.push(path.to_owned());
        if code.contains('R') || code.contains('C') {
            paths.extend(records.next());
        }
    }
    paths
}

/// The paths the branch at `root` changed since its merge base with `base`, sorted.
///
/// # Errors
///
/// The merge base cannot be read, or git fails.
pub fn changed_paths(git: &Git, root: &Path, base: &str) -> Result<BTreeSet<String>, Refusal> {
    let commit = merge_base(git, root, base)?;
    let committed = call(
        git,
        root,
        &["diff", "--name-only", "--no-renames", "-z", &commit, "HEAD"],
    )?;
    if !committed.status.success() {
        return Err(Refusal::Git(message(&committed)));
    }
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
    if !status.status.success() {
        return Err(Refusal::Git(message(&status)));
    }
    let mut paths: BTreeSet<String> = records(&committed.stdout).collect();
    paths.extend(status_paths(&status.stdout));
    Ok(paths)
}
