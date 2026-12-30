//! Yard Log's folder, `.yard/<branch>/` at the top of the worktree: reading its files, and the
//! changes that turn them into the files of Yard Log as it is to be written.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use loft_ports::journal::Changes;
use loft_ports::path::RelPath;
use loft_ports::sync::read_if_present;
use yardlog::YardLog;
use yardlog::codec::ROOT;

use crate::YardStoreError;

/// The directory at the top of the worktree that holds every branch's Yard Log.
pub const YARD: &str = ".yard";

/// The line of `.gitattributes` that routes the files of Yard Log to `loft merge-driver`.
pub const ATTRIBUTE: &str = ".yard/**/*.yaml merge=loft";

/// One branch's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folder {
    tree: PathBuf,
    /// The folder's path from the top of the worktree.
    rel: String,
}

impl Folder {
    /// The folder of `branch`'s Yard Log, where each `/` of the branch's name separates
    /// directories.
    pub(crate) fn of(tree: &Path, branch: &str) -> Result<Self, YardStoreError> {
        let named = !branch.is_empty()
            && branch
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..")
            && !branch.contains('\\');
        if !named {
            return Err(YardStoreError::Branch(branch.to_owned()));
        }
        Ok(Self {
            tree: tree.to_owned(),
            rel: format!("{YARD}/{branch}"),
        })
    }

    pub(crate) fn rel(&self) -> &str {
        &self.rel
    }

    /// The path from the top of the worktree of the folder's file `name`.
    pub(crate) fn rel_path(&self, name: &str) -> RelPath {
        RelPath::new(format!("{}/{name}", self.rel))
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.tree.join(&self.rel)
    }

    /// A file's bytes, or none where it is not there.
    pub(crate) fn read(&self, name: &str) -> Result<Option<Vec<u8>>, YardStoreError> {
        Ok(read_if_present(&self.path().join(name))?)
    }

    /// The root's bytes, or none where Yard Log was never opened.
    pub(crate) fn root(&self) -> Result<Option<Vec<u8>>, YardStoreError> {
        self.read(ROOT)
    }

    /// A symbolic link that the folder holds at any depth, by its path from there: none where it
    /// holds none. A folder below it that holds a root is another branch's, and a folder that
    /// cannot be listed is for the reading of its files to name.
    pub(crate) fn link(&self) -> Option<String> {
        link_in(&self.path(), "")
    }

    /// The files of `log` whose bytes differ from those `read` met in the folder under the same
    /// lock, by their paths from the top of the worktree; a file the read did not meet is written.
    pub(crate) fn changes(&self, read: &Read, log: &YardLog) -> Changes {
        let mut changes = Changes::default();
        for (name, text) in log.files() {
            if read.get(&name).map(Vec::as_slice) != Some(text.as_bytes()) {
                changes
                    .write
                    .insert(self.rel_path(&name), text.into_bytes());
            }
        }
        changes
    }
}

fn link_in(dir: &Path, rel: &str) -> Option<String> {
    let mut entries: Vec<_> = fs::read_dir(dir).ok()?.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    entries.into_iter().find_map(|entry| {
        // The entry's own kind, and not that of what a link leads to.
        let kind = entry.file_type().ok()?;
        let of = format!("{rel}{}", entry.file_name().to_string_lossy());
        if kind.is_symlink() {
            return Some(of);
        }
        let path = entry.path();
        let own = kind.is_dir() && !path.join(ROOT).is_file();
        own.then(|| link_in(&path, &format!("{of}/")))?
    })
}

/// `branch`'s name as a single file name: `%` and `/` escaped, so that no two branches, nor a
/// branch and a directory of another's, share a name.
pub(crate) fn file_name(branch: &str) -> String {
    branch.replace('%', "%25").replace('/', "%2F")
}

/// The bytes of each file of a Yard Log's folder that a read met, by name.
pub(crate) type Read = BTreeMap<String, Vec<u8>>;
