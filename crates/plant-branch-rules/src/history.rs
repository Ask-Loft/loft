//! A branch's history as the rules read it, through git: the commits the branch adds since its
//! merge base with the base, each with the paths it changes, `CHANGELOG.md` at the merge base and
//! at `HEAD`, and the version of `loft` at `HEAD`.

use std::fmt;
use std::path::Path;

use loft_ports::PortError;
use loft_ports::git::{Git, MergeBase, NOT_A_REPOSITORY, merge_base, succeeded};

use crate::rules::{Commit, History};

/// The base a run checks against where none is named and no pull request names one.
pub const DEFAULT_BASE: &str = "develop";

/// The changelog whose version headings the rules read.
const CHANGELOG: &str = "CHANGELOG.md";

/// The manifest whose version is `loft`'s.
const LOFT_MANIFEST: &str = "crates/loft-cli/Cargo.toml";

/// Why the history cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The directory lies outside any repository.
    NoRepository,
    /// The base names no commit.
    UnknownBase(String),
    /// The base and `HEAD` share no history.
    NoCommonAncestor(String),
    /// git failed in a way the check does not anticipate, as the port reports it.
    Git(String),
}

impl From<PortError> for Refusal {
    fn from(error: PortError) -> Self {
        match &error {
            PortError::Git { message, .. } if message.contains(NOT_A_REPOSITORY.trim_end()) => {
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
                f.write_str("the branch check needs a repository; run it inside one")
            }
            Self::UnknownBase(base) => write!(
                f,
                "the base `{base}` names no commit; fetch it, or name another with `--base`"
            ),
            Self::NoCommonAncestor(base) => {
                write!(f, "the base `{base}` shares no history with HEAD")
            }
            Self::Git(message) => f.write_str(message),
        }
    }
}

/// The base a run checks against: the one `named`, else the branch a pull request merges into
/// as its remote names it, else [`DEFAULT_BASE`].
#[must_use]
pub fn base_of(named: Option<String>, pull_request: Option<String>) -> String {
    named
        .or_else(|| {
            pull_request
                .filter(|branch| !branch.is_empty())
                .map(|branch| format!("origin/{branch}"))
        })
        .unwrap_or_else(|| DEFAULT_BASE.to_owned())
}

/// The history of the branch checked out in the repository that holds `dir`, since its merge
/// base with `base`.
///
/// # Errors
///
/// `dir` lies outside any repository, the base names no commit or shares none with `HEAD`, or
/// git fails.
pub fn read(git: &Git, dir: &Path, base: &str) -> Result<History, Refusal> {
    let since = match merge_base(git, dir, base)? {
        Some(MergeBase::Commit(commit)) => commit,
        Some(MergeBase::Unrelated) => return Err(Refusal::NoCommonAncestor(base.to_owned())),
        None => return Err(Refusal::UnknownBase(base.to_owned())),
    };
    let range = format!("{since}..HEAD");
    let log = call(
        git,
        dir,
        &[
            "log",
            "--reverse",
            "--no-merges",
            "-z",
            "--format=%H%x09%s",
            &range,
        ],
    )?;
    let mut commits = Vec::new();
    for record in records(&log) {
        let (id, subject) = record.split_once('\t').unwrap_or((&record, ""));
        let files = call(
            git,
            dir,
            &[
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-only",
                "--no-renames",
                "-r",
                "-z",
                id,
            ],
        )?;
        commits.push(Commit {
            id: id.to_owned(),
            subject: subject.to_owned(),
            files: records(&files).collect(),
        });
    }
    Ok(History {
        commits,
        changelog_before: shown(git, dir, &since, CHANGELOG)?.unwrap_or_default(),
        changelog_after: shown(git, dir, "HEAD", CHANGELOG)?.unwrap_or_default(),
        version: shown(git, dir, "HEAD", LOFT_MANIFEST)?
            .as_deref()
            .and_then(package_version)
            .unwrap_or_default(),
    })
}

/// What one git call in `dir` printed, or a refusal for a git that fails.
fn call(git: &Git, dir: &Path, args: &[&str]) -> Result<Vec<u8>, Refusal> {
    Ok(succeeded(args, git.run(dir, args)?)?)
}

/// The text of the file at `path` at `revision`, or none where the revision holds no such file.
fn shown(git: &Git, dir: &Path, revision: &str, path: &str) -> Result<Option<String>, Refusal> {
    let object = format!("{revision}:{path}");
    let args = ["show", object.as_str()];
    let output = git.run(dir, &args)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success()
        && (stderr.contains("does not exist in") || stderr.contains("exists on disk, but not in"))
    {
        return Ok(None);
    }
    let text = succeeded(&args, output)?;
    Ok(Some(String::from_utf8_lossy(&text).into_owned()))
}

/// The version of a manifest's package.
fn package_version(manifest: &str) -> Option<String> {
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[package]")
        .take_while(|line| !line.starts_with('[') || line.trim() == "[package]")
        .find_map(|line| {
            let value = line.trim().strip_prefix("version")?.trim_start();
            Some(value.strip_prefix('=')?.trim().trim_matches('"').to_owned())
        })
}

/// The NUL-ended records of `stdout`.
fn records(stdout: &[u8]) -> impl Iterator<Item = String> + '_ {
    stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| String::from_utf8_lossy(record).into_owned())
}
