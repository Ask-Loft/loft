//! The tree at a base commit, for `loft status --base <revision>`: the commit where HEAD left
//! the revision, as `git merge-base` gives it, and the files under `spec/` that the commit
//! holds, listed by `git ls-tree` and read in one `git cat-file --batch`.

use std::path::Path;
use std::process::Output;

use loftspec::change::publish::LOCK;
use loftspec::codec::Files;
use loftspec::paths::SpecPath;

use super::{GitCommand, succeeded, text};
use crate::StoreError;
use crate::fs::{SPEC, hidden};

/// The commit where HEAD left a revision, completed by the revision.
pub const MERGE_BASE: [&str; 2] = ["merge-base", "HEAD"];
/// The `-z` records of a commit's files, completed by the commit, `--` and `spec`.
pub const LIST_TREE: [&str; 3] = ["ls-tree", "-r", "-z"];
/// Each object whose id is a line of standard input, after a header of its id, type and size.
pub const BATCH: [&str; 2] = ["cat-file", "--batch"];
/// The last commit that wrote a path, completed by the path.
pub const LOCK_WRITTEN: [&str; 4] = ["log", "-1", "--format=%H", "--"];
/// Every commit that wrote a path, oldest first, completed by the path.
pub const LOCK_HISTORY: [&str; 4] = ["log", "--reverse", "--format=%H", "--"];

/// What `git merge-base HEAD <revision>` says of a revision that names a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeBase {
    /// The commit where HEAD left the revision.
    Commit(String),
    /// HEAD and the revision share no history.
    Unrelated,
}

impl GitCommand {
    /// The commit where HEAD left `revision`.
    ///
    /// # Errors
    ///
    /// `revision` names no commit, or git fails or cannot be run.
    pub fn merge_base(&self, root: &Path, revision: &str) -> Result<MergeBase, StoreError> {
        if revision.is_empty() || revision.starts_with('-') {
            return Err(StoreError::UnknownRevision(revision.to_owned()));
        }
        let call: Vec<&str> = MERGE_BASE.into_iter().chain([revision]).collect();
        let output = self.run(root, &call)?;
        match output.status.code() {
            Some(1) => return Ok(MergeBase::Unrelated),
            Some(128)
                if String::from_utf8_lossy(&output.stderr).contains("Not a valid object name") =>
            {
                return Err(StoreError::UnknownRevision(revision.to_owned()));
            }
            _ => {}
        }
        Ok(MergeBase::Commit(text(&succeeded(&call, output)?)))
    }

    /// The files under `spec/` that `commit` holds, by their paths under `spec/`, leaving out a
    /// path with a component that begins with `.`, as the reader does.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or answers in a shape the port does not read.
    pub fn spec_files_at(&self, root: &Path, commit: &str) -> Result<Files, StoreError> {
        Ok(self.published_at(root, commit, &[SPEC])?.1)
    }

    /// The lock beside `spec/` that `commit` holds, none where it holds none, and its files under
    /// `spec/`, as [`Self::spec_files_at`] gives them, read in one `git cat-file --batch`.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or answers in a shape the port does not read.
    pub fn lock_and_spec_at(
        &self,
        root: &Path,
        commit: &str,
    ) -> Result<(Option<Vec<u8>>, Files), StoreError> {
        self.published_at(root, commit, &[SPEC, LOCK])
    }

    /// The lock and the files under `spec/` that `commit` holds, of those the pathspecs name.
    fn published_at(
        &self,
        root: &Path,
        commit: &str,
        pathspecs: &[&str],
    ) -> Result<(Option<Vec<u8>>, Files), StoreError> {
        let call: Vec<&str> = LIST_TREE
            .into_iter()
            .chain([commit, "--"])
            .chain(pathspecs.iter().copied())
            .collect();
        let listed = succeeded(&call, self.run(root, &call)?)?;
        let blobs = blobs(&listed, &call)?;
        let mut input = String::new();
        for (object, _) in &blobs {
            input.push_str(object);
            input.push('\n');
        }
        let call = BATCH;
        let output = self.run_with_input(root, &call, input.as_bytes())?;
        let answer = succeeded(&call, output)?;
        let (mut lock, mut files) = (None, Files::new());
        let mut at = 0;
        for (object, path) in blobs {
            let (bytes, next) = object_at(&answer, at, &object).ok_or_else(|| StoreError::Git {
                call: call.join(" "),
                message: format!("no object {object} for {}", path.display()),
            })?;
            match path {
                Listed::Lock => lock = Some(bytes.to_vec()),
                Listed::Spec(path) => {
                    files.insert(SpecPath::new(&path), bytes.to_vec());
                }
            }
            at = next;
        }
        Ok((lock, files))
    }

    /// Every commit that wrote the lock beside `spec/`, oldest first.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn lock_history(&self, root: &Path) -> Result<Vec<String>, StoreError> {
        let call: Vec<&str> = LOCK_HISTORY.into_iter().chain([LOCK]).collect();
        let listed = succeeded(&call, self.run(root, &call)?)?;
        Ok(String::from_utf8_lossy(&listed)
            .lines()
            .map(str::to_owned)
            .collect())
    }

    /// The commit that last wrote the lock beside `spec/`, the publish commit the lock pins; none
    /// where no commit wrote it.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn lock_written(&self, root: &Path) -> Result<Option<String>, StoreError> {
        let call: Vec<&str> = LOCK_WRITTEN.into_iter().chain([LOCK]).collect();
        let commit = text(&succeeded(&call, self.run(root, &call)?)?);
        Ok(Some(commit).filter(|commit| !commit.is_empty()))
    }

    /// Runs one call with `input` on its standard input.
    fn run_with_input(
        &self,
        root: &Path,
        call: &[&str],
        input: &[u8],
    ) -> Result<Output, StoreError> {
        Ok(self.git.run_with_input(root, call, input)?)
    }
}

/// A blob that a commit lists: the lock beside `spec/`, or a file by its path under `spec/`.
enum Listed {
    Lock,
    Spec(String),
}

impl Listed {
    fn display(&self) -> &str {
        match self {
            Self::Lock => LOCK,
            Self::Spec(path) => path,
        }
    }
}

/// The object id of each blob of `ls-tree -z` records, whose paths run from the working
/// directory, with the lock or its path under `spec/`.
fn blobs(listed: &[u8], call: &[&str]) -> Result<Vec<(String, Listed)>, StoreError> {
    let unread = |record: &str| StoreError::Git {
        call: call.join(" "),
        message: format!("a record the port does not read: {record:?}"),
    };
    let mut blobs = Vec::new();
    for record in listed
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let record = String::from_utf8_lossy(record);
        let (header, path) = record.split_once('\t').ok_or_else(|| unread(&record))?;
        let mut fields = header.split(' ');
        let (Some(_mode), Some(kind), Some(object)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(unread(&record));
        };
        if kind != "blob" {
            continue;
        }
        if path == LOCK {
            blobs.push((object.to_owned(), Listed::Lock));
            continue;
        }
        let Some(path) = path
            .strip_prefix(SPEC)
            .and_then(|rest| rest.strip_prefix('/'))
        else {
            return Err(unread(&record));
        };
        if path.split('/').any(hidden) {
            continue;
        }
        blobs.push((object.to_owned(), Listed::Spec(path.to_owned())));
    }
    Ok(blobs)
}

/// The bytes of the object of a `cat-file --batch` answer that starts at `at`, when it is
/// `object`, and where the next one starts.
fn object_at<'a>(answer: &'a [u8], at: usize, object: &str) -> Option<(&'a [u8], usize)> {
    let rest = answer.get(at..)?;
    let end = rest.iter().position(|byte| *byte == b'\n')?;
    let header = String::from_utf8_lossy(&rest[..end]);
    let mut fields = header.split(' ');
    let (Some(id), Some(_kind), Some(size)) = (fields.next(), fields.next(), fields.next()) else {
        return None;
    };
    let size: usize = size.parse().ok()?;
    let start = end + 1;
    if id != object || rest.get(start + size) != Some(&b'\n') {
        return None;
    }
    Some((&rest[start..start + size], at + start + size + 1))
}
