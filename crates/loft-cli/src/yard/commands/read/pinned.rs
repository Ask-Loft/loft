//! Where an Assembly's pinned spec diff is held (the decision "An approved spec diff's commit is
//! found by its state root"): the earliest commit of the Assembly's branch whose `spec/` holds the
//! pinned state root, searched from the branch's merge base with its base as git last fetched it,
//! that merge base included, to the branch's head. A pin keeps the state root alone, so the commit
//! is found again at each read: the commit of `spec/` made after the person approved it, or its
//! rewrite after a rebase. A commit the branch does not hold, such as one a rebase replaced that
//! only git's reflog keeps, is never searched. Nothing is fetched.

use std::cell::OnceCell;
use std::path::Path;

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};

use crate::yard::branch::Branch;
use crate::yard::session::guard::state_root;

/// The commits of a branch that may hold a pinned state root, oldest first: its merge base with
/// its base, then each commit since that changed a file under `spec/`, each with the state root
/// its `spec/` was read to hold, once read.
pub struct Holding<'a> {
    tree: &'a Path,
    searched: Vec<Searched>,
}

/// A commit searched, and the state root its `spec/` holds: unread until it is asked for, and none
/// where its `spec/` does not read or its references do not resolve.
struct Searched {
    commit: String,
    root: OnceCell<Option<String>>,
}

impl<'a> Holding<'a> {
    /// The commits `branch` searches for a pinned state root, from its merge base with `base`, as
    /// git last fetched it, to its head; none where git gives no merge base. Where git gives no
    /// log of the commits since, the merge base alone is searched.
    pub fn of(branch: &'a Branch, base: &str) -> Option<Self> {
        let tree = branch.tree();
        let (_, merge_base) = branch.git.fetched_merge_base(tree, base).ok().flatten()?;
        let since = branch.git.commits(tree, Some(&merge_base)).ok().flatten();
        let changed_spec = (since.into_iter().flatten())
            .filter(|commit| (commit.files.iter()).any(|file| file.path.starts_with("spec/")))
            .map(|commit| commit.hash);
        let searched = (std::iter::once(merge_base).chain(changed_spec))
            .map(|commit| Searched {
                commit,
                root: OnceCell::new(),
            })
            .collect();
        Some(Self { tree, searched })
    }

    /// The earliest commit searched whose `spec/` holds the state root `state_root`; none where
    /// no commit of the branch holds it.
    pub fn find(&self, state_root: &str) -> Option<String> {
        (self.searched.iter())
            .find(|searched| {
                let root = (searched.root).get_or_init(|| root_at(self.tree, &searched.commit));
                root.as_deref() == Some(state_root)
            })
            .map(|searched| searched.commit.clone())
    }
}

/// The earliest commit of `branch`, from its merge base with `base` to its head, whose `spec/`
/// holds the state root `state_root`; none where no commit of the branch holds it, or git cannot
/// say.
pub fn holding(branch: &Branch, base: &str, state_root: &str) -> Option<String> {
    Holding::of(branch, base)?.find(state_root)
}

/// Puts into the Assembly of a read's `fields`, a read of `branch`'s own Yard Log, the commit of
/// the branch that holds each state root it pinned: the pinned spec diff's `commit`, or
/// `committed: false` where no commit of the branch holds it, and each pin's `commit` where one
/// holds it.
pub fn put(branch: &Branch, fields: &mut Value) {
    let Some(base) = fields["yardLog"]["base"].as_str().map(str::to_owned) else {
        return;
    };
    let Some(assembly) = fields["yardLog"].get_mut("assembly") else {
        return;
    };
    // A pinned spec diff is pinned by the last of the pins.
    if assembly["pins"].as_array().is_none_or(Vec::is_empty) {
        return;
    }
    let pinned_diff = assembly["specDiff"]["pinned"] == true;
    let holding = Holding::of(branch, &base);
    let found = |root: &Value| holding.as_ref()?.find(root.as_str()?);
    if pinned_diff {
        let diff = &mut assembly["specDiff"];
        match found(&diff["stateRoot"]) {
            Some(commit) => diff["commit"] = json!(commit),
            None => diff["committed"] = json!(false),
        }
    }
    for pin in assembly["pins"].as_array_mut().into_iter().flatten() {
        if let Some(commit) = found(&pin["stateRoot"]) {
            pin["commit"] = json!(commit);
        }
    }
}

/// The state root of the specification `spec/` holds at `commit`, read through git under `tree`:
/// none where it does not read or its references do not resolve.
fn root_at(tree: &Path, commit: &str) -> Option<String> {
    state_root(&GitCommand::default().spec_files_at(tree, commit).ok()?)
}
