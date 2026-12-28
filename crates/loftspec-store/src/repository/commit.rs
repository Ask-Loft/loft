//! What a commit would hold and what it held: the files `git commit` takes from the index and
//! from the working tree, given `--all`, pathspecs or `--include`, what of `spec/` it would
//! leave behind, the files under `spec/` git ignores, which no commit holds, and the commit
//! checked out with the paths it changes.

use std::path::Path;

use loft_ports::git;

use super::{GitCommand, succeeded, text};
use crate::StoreError;
use crate::fs::{SPEC, hidden};

/// The paths staged in the index, from the top level, each ended by a NUL; a rename is its two
/// paths, as every call that reads what a commit would hold gives it.
pub const STAGED: [&str; 5] = ["diff", "--cached", "--name-only", "--no-renames", "-z"];
/// The tracked paths changed in the working tree and not staged, as `git commit --all` would
/// stage them, from the top level, each ended by a NUL.
pub const UNSTAGED: [&str; 4] = ["diff", "--name-only", "--no-renames", "-z"];
/// The tracked paths changed against `HEAD`, staged or not, that the pathspecs after it name,
/// as a commit given those pathspecs holds them, from the top level, each ended by a NUL.
pub const CHANGED: [&str; 6] = ["diff", "HEAD", "--name-only", "--no-renames", "-z", "--"];
/// The files git ignores in the working tree that the pathspecs after it name, from the top
/// level, each ended by a NUL.
pub const IGNORED: [&str; 7] = [
    "ls-files",
    "-z",
    "--others",
    "--ignored",
    "--exclude-standard",
    "--full-name",
    "--",
];

/// The commit checked out; exit 1, printing nothing, before the first commit.
pub const HEAD: [&str; 4] = ["rev-parse", "-q", "--verify", "HEAD"];
pub use loft_ports::git::COMMIT_FILES;
/// The newest entries of the reflog of `HEAD`, each its commit, `HEAD@{<seconds>}` and its
/// subject, separated by tabs and ended by a NUL; `-n` is completed by the count.
pub const REFLOG: [&str; 5] = ["log", "-g", "-z", "--date=unix", "-n"];
/// The format and the reference that follow the count of [`REFLOG`].
pub const REFLOG_OF: [&str; 2] = ["--format=%H%x09%gd%x09%gs", "HEAD"];

/// One entry of the reflog of `HEAD`: the commit it came to name, the entry's selector
/// `HEAD@{<seconds>}` and its subject, such as `commit: …` or `checkout: …`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logged {
    pub commit: String,
    pub at: String,
    pub subject: String,
}

impl Logged {
    /// Whether the entry records a commit made, an amend or a first commit included.
    #[must_use]
    pub fn made(&self) -> bool {
        self.subject.starts_with("commit:") || self.subject.starts_with("commit (")
    }
}

/// What a `git commit` is given that changes what it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Committing {
    /// `-a` or `--all`: the tracked files changed are staged first.
    pub all: bool,
    /// `-i` or `--include`: the files staged are held beside those the pathspecs name.
    pub include: bool,
    /// The pathspecs, as written, relative to the directory the commit runs in.
    pub paths: Vec<String>,
}

/// What a commit would hold, from the top level, and the paths of those it takes from the
/// working tree rather than the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub paths: Vec<String>,
    from_tree: Vec<String>,
}

/// One porcelain v1 record: its two-letter code, its path and, for a rename or a copy, the path
/// it came from, both from the top level.
pub(super) struct Record {
    pub code: String,
    pub path: String,
    pub from: Option<String>,
}

impl GitCommand {
    /// The paths, from the top level of the repository that holds `root`, that `commit` run
    /// there would hold: given no pathspecs, those staged and, with `--all`, the tracked ones
    /// changed and not staged; given pathspecs, the tracked ones changed that they name and,
    /// with `--include`, those staged as well.
    ///
    /// # Errors
    ///
    /// `root` is not inside a repository, or git fails or cannot be run.
    pub fn committed(&self, root: &Path, commit: &Committing) -> Result<Vec<String>, StoreError> {
        Ok(self.held(root, commit)?.paths)
    }

    /// The paths under `spec/` beside `tree`, from the top level, whose content in the working
    /// tree a commit that holds `held` would not hold: an untracked file, a change the commit
    /// leaves out, and a change it holds as staged while the working tree changed it again. A
    /// path with a component under `spec/` that begins with `.` is left out, as the reader
    /// leaves it out.
    ///
    /// # Errors
    ///
    /// `tree` is not inside a repository, or git fails or cannot be run.
    pub fn left_behind(&self, tree: &Path, held: &Held) -> Result<Vec<String>, StoreError> {
        let status = self.status(tree)?;
        if status.is_empty() {
            return Ok(Vec::new());
        }
        let under = format!("{}{SPEC}/", self.prefix(tree)?);
        let behind = |path: &String, unstaged: bool, untracked: bool| {
            read_under(&under, path)
                && (untracked
                    || !held.paths.contains(path)
                    || (unstaged && !held.from_tree.contains(path)))
        };
        let mut paths: Vec<String> = Vec::new();
        for record in records(&status) {
            let untracked = record.code == "??";
            let unstaged = record
                .code
                .as_bytes()
                .get(1)
                .is_some_and(|mark| *mark != b' ');
            // The working-tree column speaks of the new path of a rename, not of the one it left.
            if behind(&record.path, unstaged, untracked) {
                paths.push(record.path.clone());
            }
            if let Some(from) = record.from.filter(|from| behind(from, false, false)) {
                paths.push(from);
            }
        }
        paths.sort_unstable();
        paths.dedup();
        Ok(paths)
    }

    /// The files under `spec/` beside `tree`, from the top level, that git ignores, which no
    /// commit holds though the reader reads them. A path with a component under `spec/` that
    /// begins with `.` is left out, as the reader leaves it out.
    ///
    /// # Errors
    ///
    /// `tree` is not inside a repository, or git fails or cannot be run.
    pub fn ignored_under_spec(&self, tree: &Path) -> Result<Vec<String>, StoreError> {
        let call: Vec<&str> = IGNORED.into_iter().chain([SPEC]).collect();
        let listed = names(&succeeded(&call, self.run(tree, &call)?)?);
        if listed.is_empty() {
            return Ok(listed);
        }
        let under = format!("{}{SPEC}/", self.prefix(tree)?);
        Ok(listed
            .into_iter()
            .filter(|path| read_under(&under, path))
            .collect())
    }

    /// What `commit` run in `root` would hold, and which of those paths it takes from the
    /// working tree rather than the index.
    ///
    /// # Errors
    ///
    /// `root` is not inside a repository, or git fails or cannot be run.
    pub fn held(&self, root: &Path, commit: &Committing) -> Result<Held, StoreError> {
        let listed = |call: &[&str]| -> Result<Vec<String>, StoreError> {
            Ok(names(&succeeded(call, self.run(root, call)?)?))
        };
        let mut paths = Vec::new();
        if commit.paths.is_empty() || commit.include {
            paths.extend(listed(&STAGED)?);
        }
        let from_tree = if commit.paths.is_empty() {
            if commit.all {
                listed(&UNSTAGED)?
            } else {
                Vec::new()
            }
        } else {
            let call: Vec<&str> = CHANGED
                .into_iter()
                .chain(commit.paths.iter().map(String::as_str))
                .collect();
            listed(&call)?
        };
        paths.extend(from_tree.iter().cloned());
        paths.sort_unstable();
        paths.dedup();
        Ok(Held { paths, from_tree })
    }

    /// The commit checked out in the repository that holds `root`, or none before its first
    /// commit.
    ///
    /// # Errors
    ///
    /// `root` is not inside a repository, or git fails or cannot be run.
    pub fn head(&self, root: &Path) -> Result<Option<String>, StoreError> {
        let output = self.run(root, &HEAD)?;
        if git::outside_a_repository(&output) {
            return Err(StoreError::NotARepository(root.to_owned()));
        }
        Ok(git::if_found(&HEAD, output)?.map(|out| text(&out)))
    }

    /// The paths, from the top level, that `commit` changes against its first parent, or holds
    /// where it has none.
    ///
    /// # Errors
    ///
    /// `commit` names no commit, `root` is not inside a repository, or git fails or cannot be
    /// run.
    pub fn commit_files(&self, root: &Path, commit: &str) -> Result<Vec<String>, StoreError> {
        let call: Vec<&str> = COMMIT_FILES.into_iter().chain([commit]).collect();
        Ok(names(&succeeded(&call, self.run(root, &call)?)?))
    }

    /// The paths, from the top level, that the index of the repository that holds `root` changes
    /// against the commit checked out: while a merge or a rebase is stopped, those it brought and
    /// staged, with those it left unmerged.
    ///
    /// # Errors
    ///
    /// `root` is not inside a repository, or git fails or cannot be run.
    pub fn staged(&self, root: &Path) -> Result<Vec<String>, StoreError> {
        Ok(names(&succeeded(&STAGED, self.run(root, &STAGED)?)?))
    }

    /// The newest `count` entries of the reflog of `HEAD` in the repository that holds `root`,
    /// newest first.
    ///
    /// # Errors
    ///
    /// No commit is checked out, `root` is not inside a repository, or git fails or cannot be
    /// run.
    pub fn reflog(&self, root: &Path, count: usize) -> Result<Vec<Logged>, StoreError> {
        let count = count.to_string();
        let call: Vec<&str> = REFLOG
            .into_iter()
            .chain([count.as_str()])
            .chain(REFLOG_OF)
            .collect();
        let out = succeeded(&call, self.run(root, &call)?)?;
        Ok(names(&out)
            .into_iter()
            .filter_map(|record| {
                let mut fields = record.splitn(3, '\t');
                Some(Logged {
                    commit: fields.next()?.to_owned(),
                    at: fields.next()?.to_owned(),
                    subject: fields.next()?.to_owned(),
                })
            })
            .collect())
    }
}

/// Whether the reader reads `path` as a file of the tree whose `spec/` is `under`, both from the
/// top level: it lies under `spec/`, and no component below `spec/` begins with `.`.
fn read_under(under: &str, path: &str) -> bool {
    path.strip_prefix(under)
        .is_some_and(|rest| !rest.split('/').any(hidden))
}

/// The records of a porcelain v1 `-z` status.
pub(super) fn records(status: &[u8]) -> Vec<Record> {
    let mut fields = status
        .split(|byte| *byte == 0)
        .map(|field| String::from_utf8_lossy(field).into_owned());
    let mut records = Vec::new();
    while let Some(record) = fields.next() {
        let Some((code, path)) = record.split_at_checked(3) else {
            continue;
        };
        let code = code.get(..2).unwrap_or(code).to_owned();
        let from = code.contains(['R', 'C']).then(|| fields.next()).flatten();
        records.push(Record {
            code,
            path: path.to_owned(),
            from,
        });
    }
    records
}

/// The NUL-ended paths of a `--name-only -z` listing.
fn names(out: &[u8]) -> Vec<String> {
    git::records(out).collect()
}
