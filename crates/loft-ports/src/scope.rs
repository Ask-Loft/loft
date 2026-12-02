//! What a journal saves: the root its files lie under, the directory it stages them in, and,
//! where it has one, the floor it keeps to and the files it also saves beside the floor. The
//! checks of a journal and the finishing of its plan read the scope alone; the journal drives a
//! save over it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{PortError, io_error};

/// A file's path from the root, its parts separated by `/`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RelPath(String);

impl RelPath {
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The files under one root that one journal saves, and where it stages them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scope {
    root: PathBuf,
    dir: PathBuf,
    floor: Option<String>,
    beside: BTreeSet<String>,
}

impl Scope {
    /// Every file under `root`, staged in `dir`.
    pub(crate) fn new(root: PathBuf, dir: PathBuf) -> Self {
        Self {
            root,
            dir,
            floor: None,
            beside: BTreeSet::new(),
        }
    }

    /// The same scope, kept to the files under `floor`, a directory under the root.
    pub(crate) fn keeping(mut self, floor: &str) -> Self {
        self.floor = Some(floor.to_owned());
        self
    }

    /// The same scope, which also holds the files at `paths`, outside its floor.
    pub(crate) fn beside(mut self, paths: &[&str]) -> Self {
        self.beside
            .extend(paths.iter().map(|&path| path.to_owned()));
        self
    }

    /// Whether the scope holds the file at `path`: any with no floor, or else one under the
    /// floor or named beside it.
    pub(crate) fn saves(&self, path: &str) -> bool {
        self.floor.is_none() || self.under_floor(path) || self.beside.contains(path)
    }

    /// Whether `path` lies under the scope's floor, where it has one.
    pub(crate) fn under_floor(&self, path: &str) -> bool {
        self.floor.as_ref().is_some_and(|floor| {
            let under = path.strip_prefix(floor.as_str());
            under.is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// The floor's path from the root, where the scope has one.
    pub(crate) fn floor_name(&self) -> Option<&str> {
        self.floor.as_deref()
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The directory below which a removal may remove a directory it leaves empty: the floor,
    /// or the root without one.
    pub(crate) fn floor(&self) -> PathBuf {
        self.floor
            .as_ref()
            .map_or_else(|| self.root.clone(), |floor| self.root.join(floor))
    }

    /// Deletes the journal's directory, and the directory that holds it too when nothing else
    /// is in it.
    pub(crate) fn discard(&self) -> Result<(), PortError> {
        fs::remove_dir_all(&self.dir).map_err(io_error(&self.dir))?;
        if let Some(parent) = self.dir.parent() {
            let _ = fs::remove_dir(parent);
        }
        Ok(())
    }
}
