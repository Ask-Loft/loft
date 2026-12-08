//! A branch's history as the rules read it, through git: the commits the branch adds since its
//! merge base with the base, merges included, each after its parents, with its parents and the
//! paths it changes; and, for a commit that changes `CHANGELOG.md`, the file at its first parent
//! and at it, with the version of `loft` at it.

use std::path::Path;

use loft_ports::git::{BaseRefusal, COMMIT_FILES, Git, base_commit, records, succeeded};

use crate::commit::{Changelog, Commit};

/// The bases a run tries, in order, where none is named and no pull request names one: the local
/// `develop`, and where it names no commit, `develop` as `origin` last gave it.
const DEFAULT_BASES: [&str; 2] = ["develop", "origin/develop"];

/// The changelog whose version headings the rules read.
const CHANGELOG: &str = "CHANGELOG.md";

/// The manifest whose version is `loft`'s.
const LOFT_MANIFEST: &str = "crates/loft-cli/Cargo.toml";

/// The bases a run tries, in order: the one `named`, else the branch a pull request merges into
/// as its remote names it, else [`DEFAULT_BASES`].
#[must_use]
pub fn bases_of(named: Option<String>, pull_request: Option<String>) -> Vec<String> {
    named
        .or_else(|| {
            pull_request
                .filter(|branch| !branch.is_empty())
                .map(|branch| format!("origin/{branch}"))
        })
        .map_or_else(
            || DEFAULT_BASES.map(str::to_owned).to_vec(),
            |base| vec![base],
        )
}

/// The commits the branch checked out in the repository that holds `dir` adds since its merge
/// base with the first of `bases` that names a commit, each after its parents.
///
/// # Errors
///
/// `dir` lies outside any repository, no base names a commit, the one that does shares none with
/// `HEAD`, or git fails.
pub fn read(git: &Git, dir: &Path, bases: &[String]) -> Result<Vec<Commit>, BaseRefusal> {
    let since = since(git, dir, bases)?;
    let range = format!("{since}..HEAD");
    let log = call_git(
        git,
        dir,
        &[
            "log",
            "--reverse",
            "--topo-order",
            "-z",
            "--format=%H%x09%P%x09%s",
            &range,
        ],
    )?;
    records(&log)
        .map(|record| {
            let mut fields = record.splitn(3, '\t');
            let id = fields.next().unwrap_or_default().to_owned();
            let parents: Vec<String> = fields
                .next()
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            let subject = fields.next().unwrap_or_default().to_owned();
            let files = if parents.len() > 1 {
                Vec::new()
            } else {
                let call: Vec<&str> = COMMIT_FILES.into_iter().chain([id.as_str()]).collect();
                records(&call_git(git, dir, &call)?).collect()
            };
            let changelog = if files.iter().any(|file| file == CHANGELOG) {
                Some(changelog(git, dir, &id, parents.first())?)
            } else {
                None
            };
            Ok(Commit {
                id,
                parents,
                subject,
                files,
                changelog,
            })
        })
        .collect()
}

/// The merge base of `HEAD` with the first of `bases` that names a commit, or the refusal of the
/// first base where none does.
fn since(git: &Git, dir: &Path, bases: &[String]) -> Result<String, BaseRefusal> {
    let mut first = None;
    for base in bases {
        match base_commit(git, dir, base) {
            Err(BaseRefusal::UnknownBase(_)) => {
                first.get_or_insert(BaseRefusal::UnknownBase(base.clone()));
            }
            found => return found,
        }
    }
    Err(first.unwrap_or_else(|| BaseRefusal::UnknownBase(String::new())))
}

/// What the rules read of the change `commit`, whose first parent is `parent`, makes to
/// `CHANGELOG.md`.
fn changelog(
    git: &Git,
    dir: &Path,
    commit: &str,
    parent: Option<&String>,
) -> Result<Changelog, BaseRefusal> {
    let before = match parent {
        Some(parent) => shown(git, dir, parent, CHANGELOG)?,
        None => None,
    };
    Ok(Changelog {
        before: before.unwrap_or_default(),
        after: shown(git, dir, commit, CHANGELOG)?.unwrap_or_default(),
        version: shown(git, dir, commit, LOFT_MANIFEST)?
            .as_deref()
            .and_then(package_version)
            .unwrap_or_default(),
    })
}

/// What one git call in `dir` printed, or a refusal for a git that fails.
fn call_git(git: &Git, dir: &Path, args: &[&str]) -> Result<Vec<u8>, BaseRefusal> {
    Ok(succeeded(args, git.run(dir, args)?)?)
}

/// The text of the file at `path` at `revision`, or none where the revision holds no such file.
fn shown(git: &Git, dir: &Path, revision: &str, path: &str) -> Result<Option<String>, BaseRefusal> {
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
