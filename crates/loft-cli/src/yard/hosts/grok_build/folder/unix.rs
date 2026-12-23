//! Folders by their descriptors: a name is looked up in the folder that was opened, wherever that lies by now.

use std::fs::File;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};

/// How everything is opened: to read, for no program this one runs, and with no wait for a pipe's other end.
const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOCTTY);

/// A folder that is open.
pub struct Folder(OwnedFd);

impl Folder {
    /// The folder at `path`, which links may lead to.
    pub fn at(path: &Path) -> Option<Self> {
        let folder = open(path, READ | OFlags::DIRECTORY, Mode::empty());
        folder.ok().map(Self)
    }

    /// The folder `name` in it, where that is no link.
    pub fn within(self, name: &str) -> Option<Self> {
        let flags = READ | OFlags::DIRECTORY | OFlags::NOFOLLOW;
        openat(&self.0, name, flags, Mode::empty()).ok().map(Self)
    }

    /// The file `name` in it. What is seen to be none is not opened, which could wake a pipe's writer.
    pub fn file(&self, name: &str) -> Option<File> {
        let seen = statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
        let is_file = FileType::from_raw_mode(seen.st_mode) == FileType::RegularFile;
        is_file.then(|| self.opened(name)).flatten()
    }

    /// The file `name`, whatever it was seen to be before: what was opened says what it is.
    pub(super) fn opened(&self, name: &str) -> Option<File> {
        let flags = READ | OFlags::NOFOLLOW;
        let file = File::from(openat(&self.0, name, flags, Mode::empty()).ok()?);
        file.metadata().ok()?.is_file().then_some(file)
    }
}
