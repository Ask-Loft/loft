//! Whether the specification beside a directory holds a change against the commit checked out
//! (the Feature "Keep each agent's mode"), as the Claude and Codex hooks ask at a tool call's end:
//! git answers for the nearest directory at or above it that holds `spec/loftspec.yaml`.

use std::path::{Path, PathBuf};

use loftspec::codec::MANIFEST;
use loftspec_store::repository::GitCommand;

/// Whether `spec/` beside the tree that holds `dir` holds a change; none where no directory at
/// or above `dir` holds a specification or git cannot answer.
pub fn changed(dir: &Path) -> Option<bool> {
    let root = holding_spec(dir)?;
    GitCommand::default().spec_changed(&root).ok()
}

/// Whether a directory at or above `dir` holds a specification.
pub fn holds_spec(dir: &Path) -> bool {
    holding_spec(dir).is_some()
}

/// The nearest directory at or above `dir` that holds the specification's manifest.
fn holding_spec(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|each| each.join("spec").join(MANIFEST).is_file())
        .map(Path::to_path_buf)
}
