//! A file below Grok's home, read by the folders that lead to it as they were opened: each is opened within the
//! one before it, which stays what it was whatever another process puts in its place, and nothing on the way is
//! followed where it is a link. What was opened is a file or is not read, and no open waits.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::io::Read as _;
use std::path::Path;

#[cfg(unix)]
use unix::Folder;
#[cfg(windows)]
use windows::Folder;

/// The bytes of the file `name` below `home`, by the folders `way` from there: none where one of them or the
/// file is a link or missing, where the file is no regular one, or where it holds more than `most` bytes.
/// `home` itself is the person's to place, also through a link.
pub fn read(home: &Path, way: &[&str], name: &str, most: u64) -> Option<Vec<u8>> {
    let mut folder = Folder::at(home)?;
    for step in way {
        folder = folder.within(step)?;
    }
    let mut bytes = Vec::new();
    let file = folder.file(name)?;
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    let whole = u64::try_from(bytes.len()).is_ok_and(|size| size <= most);
    whole.then_some(bytes)
}

#[cfg(test)]
mod tests;
