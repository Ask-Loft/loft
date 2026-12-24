//! A wave's parent (the Feature "Nest a branch under a stage"): the root of the Yard Log of the
//! parent's branch, where the machine holds one, found in the worktree that is on that branch, or
//! else under `.yard/<branch>/` of the store's own worktree, where a merge brings it in a
//! repository that commits `.yard/`. A sub-assembly's main is read whole, and only from the
//! worktree on its branch: by that branch as the sub-assembly starts, and by its key once the
//! sub-assembly's root names it; a main's sub-assembly is read the same way, by its branch. Where
//! either is not found, the lookup says why. Whether a sub-assembly a main records as started was
//! ever saved is read under its lock, in the worktree on its branch.

use std::fmt;

use yardlog::log::Root;
use yardlog::{Format, YardLog, YardLogKey};

use super::{Held, YardStore};
use crate::files::Folder;
use crate::git::{Worktree, YardGit};
use crate::{Place, YardStoreError};

impl YardStore {
    /// The root of the Yard Log of `branch`, a wave's parent's, as the worktree on that branch
    /// holds it, else as this store's worktree holds it under `.yard/<branch>/`: none where
    /// neither holds one, or `branch` is this store's own, and the format of a root newer than
    /// this `loft` reads. A branch is never its own parent, and reading its root would wait on
    /// the lock a write of it holds.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, `branch` names no folder of Yard Log, or a root found cannot be
    /// read.
    pub fn parent_root(
        &self,
        git: &YardGit,
        branch: &str,
    ) -> Result<Option<Result<Root, Format>>, YardStoreError> {
        if branch == self.branch {
            return Ok(None);
        }
        let worktrees = git.worktrees(&self.place.tree)?;
        if let Some(there) = worktree_on(git, &worktrees, branch)?
            && let Some(root) = Self::new(there)?.root_if_any()?
        {
            return Ok(Some(root));
        }
        Self::new(self.place.on(branch))?.root_if_any()
    }

    /// The Yard Log of `branch`, whole, as the worktree on that branch holds it, with the store of
    /// that worktree taken as on it: a sub-assembly's main's as the sub-assembly starts (the
    /// Feature "Start a sub-assembly"), or a main's sub-assembly's, the one whose key is `key`, as
    /// the main records its merge (the Feature "Ship a split feature"). It is never looked for
    /// under this store's worktree, since the other's own worktree is where its Yard Log takes the
    /// record.
    ///
    /// # Errors
    ///
    /// No worktree is on `branch`, the one on it holds no Yard Log of it, or `branch` is this
    /// store's own; the Yard Log there is not the one whose key is `key`, or is newer than this
    /// `loft` reads; or git fails or cannot be run, `branch` names no folder of Yard Log, or a file
    /// of the Yard Log found does not read.
    pub fn log_on(
        &self,
        git: &YardGit,
        branch: &str,
        key: Option<YardLogKey>,
    ) -> Result<(Self, YardLog), Unfound> {
        let unreadable = |error| Unfound::Unreadable(Sought::On(branch.to_owned()), error);
        if branch == self.branch {
            return Err(Unfound::Absent(Sought::On(branch.to_owned())));
        }
        let worktrees = git.worktrees(&self.place.tree).map_err(unreadable)?;
        self.log_among(git, &worktrees, branch, key)
    }

    /// As [`Self::log_on`], among `worktrees`, the repository's worktrees as a caller that looks
    /// up several branches' Yard Logs listed them once.
    ///
    /// # Errors
    ///
    /// As [`Self::log_on`].
    pub fn log_among(
        &self,
        git: &YardGit,
        worktrees: &[Worktree],
        branch: &str,
        key: Option<YardLogKey>,
    ) -> Result<(Self, YardLog), Unfound> {
        let sought = || Sought::On(branch.to_owned());
        let unreadable = |error| Unfound::Unreadable(sought(), error);
        if branch == self.branch {
            return Err(Unfound::Absent(sought()));
        }
        let Some(there) = worktree_on(git, worktrees, branch).map_err(unreadable)? else {
            return Err(Unfound::Absent(sought()));
        };
        let store = Self::new(there).map_err(unreadable)?;
        let log = Unfound::of(store.read().map_err(unreadable)?, sought())?;
        if let Some(key) = key.filter(|key| *key != log.root.key) {
            let (on, held) = (branch.to_owned(), log.root.key);
            return Err(Unfound::Other { on, held, key });
        }
        Ok((store, log))
    }

    /// The Yard Log of `branch` as the worktree on that branch holds it, read under its lock, which
    /// finishes a save whose journal committed and waits for one under way, so that a sub-assembly
    /// whose start was cut short before its save is told from one still saving (the Feature
    /// "Start a sub-assembly"): this store's own where `branch` is its own, and absent where no
    /// worktree on `branch` is on disk.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, `branch` names no folder of Yard Log, the worktree on it cannot
    /// be located, or a file of its Yard Log does not read.
    pub fn held_on(&self, git: &YardGit, branch: &str) -> Result<Held, YardStoreError> {
        if branch == self.branch {
            return self.read();
        }
        let worktrees = git.worktrees(&self.place.tree)?;
        let on_branch = (worktrees.iter())
            .find(|worktree| worktree.branch.as_deref() == Some(branch))
            .filter(|worktree| worktree.tree.is_dir());
        match on_branch {
            Some(worktree) => Self::new(Place::locate(git, &worktree.tree)?.on(branch))?.read(),
            None => Ok(Held::Absent),
        }
    }

    /// The Yard Log whose key is `key`, a sub-assembly's main's (the Feature "Accept a
    /// sub-assembly's part in its main"), whole, as the worktree on its branch holds it, with the
    /// store of that worktree taken as on it: the first worktree on a branch other than this
    /// store's whose Yard Log of that branch has the key. A worktree whose root does not read, or
    /// that cannot be located, is passed over.
    ///
    /// # Errors
    ///
    /// No worktree holds it, or it is newer than this `loft` reads; or git fails or cannot be run,
    /// or a file of the Yard Log found does not read.
    pub fn main_by_key(&self, git: &YardGit, key: YardLogKey) -> Result<(Self, YardLog), Unfound> {
        let unreadable = |error| Unfound::Unreadable(Sought::Main(key), error);
        let worktrees = git.worktrees(&self.place.tree).map_err(unreadable)?;
        let others = (worktrees.into_iter())
            .filter_map(|worktree| Some((worktree.branch?, worktree.tree)))
            .filter(|(branch, _)| *branch != self.branch);
        for (branch, tree) in others {
            // A Yard Log's key never changes, so each root is read with no lock taken, and only
            // the worktree whose Yard Log has the key is located, which asks git.
            let root = Folder::of(&tree, &branch).and_then(|folder| folder.read_root());
            if !matches!(root, Ok(Some(Ok(root))) if root.key == key) {
                continue;
            }
            let Ok(place) = Place::locate(git, &tree) else {
                continue;
            };
            let store = Self::new(place.on(&branch)).map_err(unreadable)?;
            let log = Unfound::of(store.read().map_err(unreadable)?, Sought::Main(key))?;
            return Ok((store, log));
        }
        Err(Unfound::Absent(Sought::Main(key)))
    }

    /// Yard Log's root as this store holds it, as [`Self::read_root`] gives it; a missing folder
    /// is not read, so that no lock is taken in it.
    fn root_if_any(&self) -> Result<Option<Result<Root, Format>>, YardStoreError> {
        if !self.folder().is_dir() {
            return Ok(None);
        }
        self.read_root()
    }
}

/// The place of the Yard Log of `branch` in the worktree of `worktrees` that is on that branch,
/// with that worktree taken as on it: none where no worktree is on `branch`, or the one on it holds
/// no folder of that Yard Log.
fn worktree_on(
    git: &YardGit,
    worktrees: &[Worktree],
    branch: &str,
) -> Result<Option<Place>, YardStoreError> {
    let on_branch = (worktrees.iter()).find(|worktree| worktree.branch.as_deref() == Some(branch));
    let Some(worktree) = on_branch else {
        return Ok(None);
    };
    if !Folder::of(&worktree.tree, branch)?.path().is_dir() {
        return Ok(None);
    }
    Ok(Some(Place::locate(git, &worktree.tree)?.on(branch)))
}

/// Another branch's Yard Log, as [`YardStore::log_on`] and [`YardStore::main_by_key`] look for it.
#[derive(Debug, Clone)]
pub enum Sought {
    /// The Yard Log of the branch the worktree on it is on.
    On(String),
    /// A main Assembly's Yard Log, by its key.
    Main(YardLogKey),
}

/// Why another branch's Yard Log was not found in the worktree on its branch. Each caller says in
/// its own words why no worktree holds it ([`Unfound::said`]).
#[derive(Debug)]
pub enum Unfound {
    /// No worktree holds it.
    Absent(Sought),
    /// The worktree on the branch `on` holds the Yard Log `held`, and not the sub-assembly's,
    /// `key`.
    Other {
        on: String,
        held: YardLogKey,
        key: YardLogKey,
    },
    /// It is written in a format newer than this `loft` reads.
    Newer(Sought, Format),
    /// It does not read.
    Unreadable(Sought, YardStoreError),
}

impl Unfound {
    /// What it says, with `absent` saying it where no worktree holds the Yard Log.
    pub fn said(self, absent: impl FnOnce() -> String) -> String {
        match self {
            Self::Absent(_) => absent(),
            unfound => unfound.to_string(),
        }
    }

    /// The Yard Log `sought` as it is `held`, where it is one this `loft` reads.
    fn of(held: Held, sought: Sought) -> Result<YardLog, Self> {
        match held {
            Held::Log(log) => Ok(*log),
            Held::Newer(format) => Err(Self::Newer(sought, format)),
            Held::Absent => Err(Self::Absent(sought)),
        }
    }
}

impl fmt::Display for Unfound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent(Sought::On(on)) => write!(f, "no worktree on `{on}` holds its Yard Log"),
            Self::Absent(Sought::Main(key)) => {
                write!(f, "no worktree holds the main Assembly's Yard Log, {key}")
            }
            Self::Other { on, held, key } => write!(
                f,
                "the worktree on `{on}` holds the Yard Log {held}, and not the sub-assembly's, {key}"
            ),
            Self::Newer(Sought::On(on), format) => write!(
                f,
                "Yard Log of `{on}` is `{format}`, newer than this `loft` reads"
            ),
            Self::Newer(Sought::Main(key), format) => write!(
                f,
                "the main Assembly's Yard Log, {key}, is `{format}`, newer than this `loft` reads"
            ),
            Self::Unreadable(Sought::On(on), error) => {
                write!(f, "Yard Log of `{on}` cannot be read: {error}")
            }
            Self::Unreadable(Sought::Main(key), error) => write!(
                f,
                "the main Assembly's Yard Log, {key}, cannot be read: {error}"
            ),
        }
    }
}
