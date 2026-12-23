//! Folders by their paths, each held open so that no other process can move, delete or replace it meanwhile.

use std::fs::{File, Metadata, OpenOptions};
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

/// `FILE_FLAG_BACKUP_SEMANTICS`, without which no folder opens.
const FOLDERS: u32 = 0x0200_0000;

/// `FILE_FLAG_OPEN_REPARSE_POINT`, which opens a link itself and not what it leads to.
const LINKS: u32 = 0x0020_0000;

/// `FILE_ATTRIBUTE_REPARSE_POINT`, which a symbolic link, a junction and whatever else stands for another
/// place have.
const LINK: u32 = 0x400;

/// `FILE_SHARE_READ` and `FILE_SHARE_WRITE`, but not `FILE_SHARE_DELETE`: others work in the folder, which
/// stays where it is.
const STAYS: u32 = 0x1 | 0x2;

/// A folder that is open, with those that lead to it.
pub struct Folder {
    path: PathBuf,
    held: Vec<File>,
}

/// What lies at `path`, opened to read as `options` say with `flags`, with what it is: none for a link.
fn opened(path: &Path, options: &mut OpenOptions, flags: u32) -> Option<(File, Metadata)> {
    let file = options.read(true).custom_flags(LINKS | flags);
    let file = file.open(path).ok()?;
    let is = file.metadata().ok()?;
    (is.file_attributes() & LINK == 0).then_some((file, is))
}

/// Opens the folder at `path`, which is no link, so that it stays there.
fn hold(path: &Path) -> Option<File> {
    let (folder, is) = opened(path, OpenOptions::new().share_mode(STAYS), FOLDERS)?;
    is.is_dir().then_some(folder)
}

impl Folder {
    /// The folder at `path`, which links may lead to.
    pub fn at(path: &Path) -> Option<Self> {
        let path = path.canonicalize().ok()?;
        let held = vec![hold(&path)?];
        Some(Self { path, held })
    }

    /// The folder `name` in it, where that is no link.
    pub fn within(mut self, name: &str) -> Option<Self> {
        self.path.push(name);
        self.held.push(hold(&self.path)?);
        Some(self)
    }

    /// The file `name` in it, which its client may replace meanwhile.
    pub fn file(&self, name: &str) -> Option<File> {
        let (file, is) = opened(&self.path.join(name), &mut OpenOptions::new(), 0)?;
        is.is_file().then_some(file)
    }
}
