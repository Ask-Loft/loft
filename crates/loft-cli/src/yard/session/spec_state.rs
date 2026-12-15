//! Whether the specification beside an agent's working tree holds a change against the commit
//! checked out (the Feature "Keep each agent's mode"), as the Claude and Codex hooks ask at a tool
//! call's end: git answers for the nearest directory at or above the tree that holds
//! `spec/loftspec.yaml`.

use std::path::{Path, PathBuf};

use loftspec::paths::MANIFEST;
use loftspec_store::repository::GitCommand;
use yardlog::Agent;
use yardlog_store::home::Home;

use crate::yard::working_tree;

/// The specification's directory beside `agent`'s working tree, which its hook names `dir`, and
/// whether its `spec/` holds a change; none where no specification lies at or above `dir` or git
/// cannot answer. With no agent named, `dir` is its working tree. The working tree, which may ask
/// git, is resolved only once a specification is found above `dir`.
pub fn changed(agent: Option<&Agent>, dir: &Path) -> Option<(PathBuf, bool)> {
    holding_spec(dir)?;
    let tree = agent
        .and_then(|agent| working_tree::resolve(Home::from_env().as_ref(), agent, dir).ok())
        .unwrap_or_else(|| dir.to_owned());
    let root = holding_spec(&tree)?;
    let changed = GitCommand::default().spec_changed(&root).ok()?;
    Some((root, changed))
}

/// Whether to post an agent's answer `changed`, where its last answer kept is `was` and its
/// tool call `edited` a file under `spec/`: where it is the agent's first answer, where it
/// differs from the last, and where an edit under `spec/` leaves it clean, since that edit moved
/// the agent to `spec` though the answer kept is the same. An agent's first answer is news even
/// when clean: its edits under `spec/` may have been heard before any answer was kept.
pub fn news(was: Option<bool>, changed: bool, edited: bool) -> bool {
    was != Some(changed) || (edited && !changed)
}

/// The nearest directory at or above `dir` that holds the specification's manifest.
pub fn holding_spec(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|each| each.join("spec").join(MANIFEST).is_file())
        .map(Path::to_path_buf)
}
