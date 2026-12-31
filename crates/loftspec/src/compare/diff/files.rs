//! The files beside the document that differ between two versions: `spec/lint.yaml` and
//! `spec/berth.yaml`, by their texts. Neither holds a node, so no list of the nodes that differ
//! names them.

use crate::base::wire::wire_names;
use crate::model::document::Companions;
use crate::paths::SpecPath;

/// How a file beside the document differs between the versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileChange {
    /// Only the newer version holds the file.
    Added,
    /// Both hold it, with texts that differ.
    Changed,
    /// Only the older version holds it.
    Removed,
}

wire_names!(FileChange {
    Added => "added",
    Changed => "changed",
    Removed => "removed",
});

/// A file beside the document that differs, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDifference {
    pub path: SpecPath,
    pub change: FileChange,
}

/// Each file beside the document that `newer` added, changed or removed against `older`, the
/// lint configuration first.
#[must_use]
pub fn file_changes(older: Companions<&str>, newer: Companions<&str>) -> Vec<FileDifference> {
    let texts = older.by_name().into_iter().zip(newer.by_name());
    texts
        .filter_map(|((name, was), (_, is))| {
            let change = match (was, is) {
                (None, Some(_)) => FileChange::Added,
                (Some(_), None) => FileChange::Removed,
                (Some(was), Some(is)) if was != is => FileChange::Changed,
                _ => return None,
            };
            let path = SpecPath::new(name);
            Some(FileDifference { path, change })
        })
        .collect()
}
