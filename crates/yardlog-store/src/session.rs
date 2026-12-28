//! The files each session writes alone for a branch's Yard Log, its token totals, its activity
//! and what its agents consulted. Each event of the session writes the file's live copy in git's
//! own directory for the worktree, whole to a temporary file beside it renamed into place, outside
//! Yard Log's lock, since only that session's events change it and they change no revision. Each
//! write of Yard Log saves the live copies that differ into Yard Log's folder through its journal,
//! so the working tree changes only when Yard Log is written. And the Yard Logs a worktree's
//! `.yard/` holds, each branch's by its folder.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use loft_ports::io_error;
use yardlog::actor::identity::SessionKey;
use yardlog::codec::ROOT;
use yardlog::codec::session::{ACTIVITY, CONSULTATION, TOKENS, writes_over};

use crate::YardStoreError;
use crate::files::{YARD, file_name};

/// A file a session writes alone in Yard Log's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionFile {
    /// The session's token totals, `tokens/<session id>.yaml`.
    Tokens,
    /// The session's activity, `activity/<session id>.yaml`.
    Activity,
    /// What the session's agents consulted, `consultation/<session id>.yaml`.
    Consultation,
}

/// A session file a write saves into Yard Log's folder: its kind, its session, its bytes and those
/// of the folder's copy it replaces, where the folder held one.
pub(crate) struct SavedFile {
    pub(crate) kind: SessionFile,
    pub(crate) session: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) replaced: Option<Vec<u8>>,
}

impl SessionFile {
    /// Every file a session writes alone.
    pub const ALL: [Self; 3] = [Self::Tokens, Self::Activity, Self::Consultation];

    /// Whether connected mode sends this file to Yard Server: the totals file and the activity
    /// file are, and what the session's agents consulted is not.
    #[must_use]
    pub const fn is_sent(self) -> bool {
        matches!(self, Self::Tokens | Self::Activity)
    }

    #[must_use]
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Tokens => TOKENS,
            Self::Activity => ACTIVITY,
            Self::Consultation => CONSULTATION,
        }
    }

    /// Session `session`'s file of this kind, by its path from Yard Log's folder or from the
    /// directory of the live copies.
    #[must_use]
    pub fn name(self, session: &str) -> String {
        format!("{}/{session}.yaml", self.folder())
    }
}

pub use yardlog::actor::identity::is_session_id;

/// The directory, under `git_yard`, `yard` in a worktree's own git directory, of the live copies
/// of the session files of `branch`'s Yard Log, named by the branch as its lock is.
#[must_use]
pub fn live_dir(git_yard: &Path, branch: &str) -> PathBuf {
    git_yard.join(format!("{}.sessions", file_name(branch)))
}

/// Refuses a session id that cannot name a file.
pub(crate) fn checked(session: &str) -> Result<(), YardStoreError> {
    if SessionKey::parse(session).is_valid() {
        Ok(())
    } else {
        Err(YardStoreError::Session(session.to_owned()))
    }
}

/// Whether a live copy of `kind` that holds `live` is saved over the copy in Yard Log's folder that
/// holds `folder`: where the folder holds none, or one that differs and is of a format this `loft`
/// writes.
pub(crate) fn saves_over(kind: SessionFile, folder: Option<&[u8]>, live: &[u8]) -> bool {
    folder.is_none_or(|folder| folder != live && writes_over(kind.folder(), folder))
}

/// Every `.yaml` file in `dir`, by its name without the extension, with its bytes; a file that
/// cannot be read is left out, and so is every file where `dir` cannot be read.
pub(crate) fn listed(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "yaml")
        })
        .filter_map(|path| {
            let key = path.file_stem()?.to_str()?.to_owned();
            Some((key, fs::read(&path).ok()?))
        })
        .collect()
}

/// What [`found`] finds in a worktree's `.yard/`, each by its path below `.yard/`, in order.
#[derive(Debug, Default)]
pub struct Found {
    /// The branches whose Yard Log it holds: each folder that holds a root.
    pub branches: Vec<String>,
    /// The symbolic links that stand for a folder of a branch, which are not followed. One
    /// that lies in a Yard Log's folder is that Yard Log's.
    pub links: Vec<String>,
}

/// The branches whose Yard Log the worktree whose top is `tree` holds under `.yard/`: each folder
/// that holds a root, by its path below `.yard/`, in order. One may lie below another: git allows
/// no branch `fix/login` beside a branch `fix`, but once `fix` is removed its Yard Log stays. A
/// symbolic link that stands for a folder of a branch is followed, and what lies behind it is
/// listed by its path through the link. No further link behind it is followed, so that the search
/// ends where one leads back to a folder above it.
///
/// # Errors
///
/// A directory under `.yard/` cannot be read.
pub fn branches(tree: &Path) -> Result<Vec<String>, YardStoreError> {
    Ok(search(tree, true, true)?.branches)
}

/// [`branches`], but following no symbolic link below `.yard/`: each that stands for a folder of a
/// branch is given beside them.
///
/// # Errors
///
/// As [`branches`].
pub fn found(tree: &Path) -> Result<Found, YardStoreError> {
    search(tree, true, false)
}

/// [`branches`], but for each whose folder lies below another's, as the page server lists them: it
/// searches every few seconds, and goes no deeper into a folder that holds a root.
///
/// # Errors
///
/// As [`branches`].
pub fn outermost(tree: &Path) -> Result<Vec<String>, YardStoreError> {
    Ok(search(tree, false, true)?.branches)
}

fn search(tree: &Path, below: bool, follow: bool) -> Result<Found, YardStoreError> {
    let mut found = Found::default();
    let within = Within {
        log: false,
        below,
        follow,
    };
    walk(&tree.join(YARD), "", within, &mut found)?;
    found.branches.sort();
    found.links.sort();
    Ok(found)
}

/// Where the search stands.
#[derive(Clone, Copy)]
struct Within {
    /// In the folder of a Yard Log.
    log: bool,
    /// Whether the search goes on below a folder that holds a root.
    below: bool,
    /// Whether a symbolic link that stands for a folder of a branch is followed: never behind
    /// another.
    follow: bool,
}

fn walk(
    dir: &Path,
    rel: &str,
    mut within: Within,
    found: &mut Found,
) -> Result<(), YardStoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        // A folder of a Yard Log's own that cannot be read is for the reading of that one to name.
        Err(_) if within.log => return Ok(()),
        Err(error) => return Err(io_error(dir)(error).into()),
    };
    if !rel.is_empty() && dir.join(ROOT).is_file() {
        found.branches.push(rel.to_owned());
        if !within.below {
            return Ok(());
        }
        within.log = true;
    }
    for entry in entries {
        let entry = entry.map_err(io_error(dir))?;
        // The entry's own kind: that of a symbolic link, and not of what it leads to.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let link = kind.is_symlink() && !within.log && entry.path().is_dir();
        if !kind.is_dir() && !link {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        // No part of a branch's name starts with a dot, so such a folder is never a branch's:
        // it is kept for what lies beside the branches, such as child Assemblies.
        if name.starts_with('.') {
            continue;
        }
        let rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if link && !within.follow {
            found.links.push(rel);
        } else {
            let follow = within.follow && !link;
            walk(&entry.path(), &rel, Within { follow, ..within }, found)?;
        }
    }
    Ok(())
}
