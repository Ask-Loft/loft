//! One member of the manifest, `spec/loftspec.yaml`, read alone, without the tree it describes: a
//! tree that `loft check` refuses still names its document and its remote.

use std::io::ErrorKind;
use std::path::Path;

use loftspec::base::yaml::{self, Value as Yaml};
use loftspec::paths::MANIFEST;

/// Why a tree's manifest gives no member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// The tree holds no manifest.
    Absent,
    /// The manifest cannot be read, or does not read as a mapping whose member is a scalar.
    Damaged,
}

/// The text of the member `name` of the manifest of the tree at `root`: none where the manifest
/// does not hold it, or holds it with no value.
///
/// # Errors
///
/// The manifest is absent or does not read.
pub fn member(root: &Path, name: &str) -> Result<Option<String>, Unread> {
    let bytes =
        std::fs::read(root.join("spec").join(MANIFEST)).map_err(|error| match error.kind() {
            ErrorKind::NotFound => Unread::Absent,
            _ => Unread::Damaged,
        })?;
    let read = yaml::read(&bytes).map_err(|_| Unread::Damaged)?;
    let Some(Yaml::Mapping(entries)) = read.map(|node| node.value) else {
        return Err(Unread::Damaged);
    };
    let entry = entries.into_iter().find(|entry| entry.key == name);
    match entry.map(|entry| entry.value.value) {
        None | Some(Yaml::Empty) => Ok(None),
        Some(Yaml::Scalar(scalar)) => Ok(Some(scalar.text)),
        Some(_) => Err(Unread::Damaged),
    }
}
