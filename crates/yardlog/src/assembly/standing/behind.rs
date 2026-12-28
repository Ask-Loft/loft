//! What a move of an Assembly's base touches (the Feature "Follow the base"): the commits its base
//! holds that its branch lacks touch it where one of them changes a file outside `spec/` that the
//! branch's own commits since the merge base change, or a spec node that its spec diff adds,
//! changes or removes, or that its answer to the intent names, itself or above it. A file under
//! `spec/` counts only by the nodes it holds, and before the Assembly has a spec diff only the
//! files count. A node the move brings in as the main Assembly's approved spec diff has it is the
//! split feature's own work, and touches neither the main nor any sub-assembly of it; any other
//! node it changes touches a main while a sub-assembly of its split has not passed its gate spec
//! approved. git, the specification and the sub-assemblies' Yard Logs are the caller's to read, so
//! it passes in what they give.

use std::collections::BTreeSet;

use crate::assembly::answered::Touch;
use crate::record::keys::Key;

/// The directory of the specification, whose files count only by the nodes they hold.
const SPEC: &str = "spec/";

/// A spec node a move of the base changes, as the caller compared `spec/` at the branch's merge
/// base with its base and at the base's tip: its key, kind and name, what the move does to it, and
/// the key of each node above it, the nearest first, where the tip holds it, else the merge base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedNode {
    pub key: Key,
    pub kind: String,
    pub name: String,
    pub touch: Touch,
    pub above: Vec<Key>,
}

/// What an Assembly holds to, by which a move of its base touches it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldTo {
    /// The files, from the top of the worktree, that the branch's own commits since its merge base
    /// with its base change.
    pub files: BTreeSet<String>,
    /// The nodes its spec diff adds, changes or removes; none before it has a spec diff.
    pub diff: Option<BTreeSet<Key>>,
    /// The nodes its answer to the intent names.
    pub named: BTreeSet<Key>,
    /// The nodes that stand at the base's tip as the approved spec diff of its main Assembly, or
    /// of itself where it is the main, has them.
    pub as_approved: BTreeSet<Key>,
    /// Whether every node the move changes touches it, but those of `as_approved`: a main whose
    /// split holds a sub-assembly, neither shipped nor dropped, that has not passed its gate spec
    /// approved, whose part a rebase onto the move would leave on no commit of the main's branch.
    pub every_node: bool,
}

/// What of a move touches an Assembly: the files and the spec nodes that do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touches {
    pub files: BTreeSet<String>,
    pub nodes: BTreeSet<Key>,
}

impl Touches {
    /// Whether the move touches the Assembly at all.
    #[must_use]
    pub fn any(&self) -> bool {
        !self.files.is_empty() || !self.nodes.is_empty()
    }
}

/// What of a move of the base touches the Assembly that holds to `held`: each of `files`, the
/// files its commits change, from the top of the worktree, and each of `nodes`, the spec nodes it
/// changes, that touches it.
#[must_use]
pub fn touches<'a>(
    files: impl IntoIterator<Item = &'a str>,
    nodes: &[MovedNode],
    held: &HeldTo,
) -> Touches {
    let files = (files.into_iter())
        .filter(|path| !path.starts_with(SPEC) && held.files.contains(*path))
        .map(str::to_owned)
        .collect();
    let Some(diff) = &held.diff else {
        return Touches {
            files,
            nodes: BTreeSet::new(),
        };
    };
    let touching = |node: &&MovedNode| {
        !held.as_approved.contains(&node.key)
            && (held.every_node
                || diff.contains(&node.key)
                || held.named.contains(&node.key)
                || node.above.iter().any(|above| held.named.contains(above)))
    };
    Touches {
        files,
        nodes: nodes.iter().filter(touching).map(|node| node.key).collect(),
    }
}
