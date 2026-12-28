//! Where an Assembly's pinned spec diff is held (the decision "An approved spec diff's commit is
//! found by its state root"): the earliest commit of the Assembly's branch whose `spec/` holds the
//! pinned state root, searched from the branch's merge base with its base as git last fetched it,
//! that merge base included, to the branch's head. A pin keeps the state root alone, so the commit
//! is found again at each read: the commit of `spec/` made after the person approved it, or its
//! rewrite after a rebase. A commit the branch does not hold, such as one a rebase replaced that
//! only git's reflog keeps, is never searched. Nothing is fetched. Where git cannot search the
//! branch, as where it gives no merge base or a rebase is stopped in the worktree, the search says
//! why, and claims no commit holds the state root.

use std::cell::OnceCell;
use std::path::Path;

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};

use crate::yard::branch::Branch;
use crate::yard::session::guard::state_root;

/// Where a branch holds a pinned state root: the earliest commit searched that holds it, none
/// where no commit searched does, or why git could not search the branch.
pub type Held = Result<Option<String>, String>;

/// The commits of a branch that may hold a pinned state root, oldest first: its merge base with
/// its base, then each commit since that changed a file under `spec/` or of which git's log lists
/// no file, as of a merge, each with the state root its `spec/` was read to hold, once read.
pub struct Holding<'a> {
    tree: &'a Path,
    searched: Vec<Searched>,
    /// Whether a rebase is stopped in the branch's worktree, once asked.
    rebasing: OnceCell<bool>,
}

/// A commit searched, and the state root its `spec/` holds: unread until it is asked for, and none
/// where its `spec/` does not read or its references do not resolve.
struct Searched {
    commit: String,
    root: OnceCell<Option<String>>,
}

impl<'a> Holding<'a> {
    /// The commits `branch` searches for a pinned state root, from its merge base with `base`, as
    /// git last fetched it, to its head. Where git gives no log of the commits since, the merge
    /// base alone is searched.
    ///
    /// # Errors
    ///
    /// git gives no merge base of the branch with `base`, or fails to; the message says which.
    pub fn of(branch: &'a Branch, base: &str) -> Result<Self, String> {
        let tree = branch.tree();
        let merge_base = match branch.git.fetched_merge_base(tree, base) {
            Ok(Some((_, merge_base))) => merge_base,
            Ok(None) => {
                return Err(format!(
                    "git gives the branch no merge base with its base `{base}` as it last fetched \
                     it"
                ));
            }
            Err(error) => {
                return Err(format!(
                    "git could not give the branch's merge base with its base `{base}`: {error}"
                ));
            }
        };
        let since = branch.git.commits(tree, Some(&merge_base)).ok().flatten();
        // git's log lists no file of a merge, which may change `spec/` all the same.
        let changed_spec = (since.into_iter().flatten())
            .filter(|commit| {
                let mut paths = commit
                    .files
                    .iter()
                    .map(|file| file.path.as_str())
                    .peekable();
                paths.peek().is_none() || paths.any(|path| path.starts_with("spec/"))
            })
            .map(|commit| commit.hash);
        let searched = (std::iter::once(merge_base).chain(changed_spec))
            .map(|commit| Searched {
                commit,
                root: OnceCell::new(),
            })
            .collect();
        Ok(Self {
            tree,
            searched,
            rebasing: OnceCell::new(),
        })
    }

    /// Where the branch holds the state root `state_root`: the earliest commit searched whose
    /// `spec/` holds it, or none where no commit of the branch does.
    ///
    /// # Errors
    ///
    /// No commit searched holds it while a rebase is stopped in the branch's worktree, whose
    /// detached head holds only the commits replayed so far.
    pub fn find(&self, state_root: &str) -> Held {
        let found = (self.searched.iter()).find(|searched| {
            let root = (searched.root).get_or_init(|| root_at(self.tree, &searched.commit));
            root.as_deref() == Some(state_root)
        });
        if let Some(searched) = found {
            return Ok(Some(searched.commit.clone()));
        }
        let rebasing = (self.rebasing).get_or_init(|| {
            let stopped = GitCommand::default().stopped_bringing(self.tree);
            stopped.is_ok_and(|stop| stop.is_some_and(|stop| stop.replays.is_some()))
        });
        if *rebasing {
            return Err(
                "a rebase is stopped in its worktree, and the branch's commits are \
                        searched once it ends"
                    .to_owned(),
            );
        }
        Ok(None)
    }
}

/// Where `branch` holds the state root `state_root`: the earliest commit, from its merge base with
/// `base` to its head, whose `spec/` holds it, none where no commit of the branch does, or why git
/// could not search the branch.
pub fn holding(branch: &Branch, base: &str, state_root: &str) -> Held {
    Holding::of(branch, base)?.find(state_root)
}

/// Puts into the Assembly of a read's `fields`, a read of `branch`'s own Yard Log, the commit of
/// the branch that holds each state root it pinned: the pinned spec diff's `commit`, or
/// `committed: false` where no commit of the branch holds it, and each pin's `commit` where one
/// holds it. Where git could not search the branch, it gives neither.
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
    let found = |root: &Value| match (&holding, root.as_str()) {
        (Ok(holding), Some(root)) => holding.find(root),
        (Err(why), _) => Err(why.clone()),
        (_, None) => Err("the pin names no state root".to_owned()),
    };
    if pinned_diff {
        let diff = &mut assembly["specDiff"];
        match found(&diff["stateRoot"]) {
            Ok(Some(commit)) => diff["commit"] = json!(commit),
            Ok(None) => diff["committed"] = json!(false),
            Err(_) => {}
        }
    }
    for pin in assembly["pins"].as_array_mut().into_iter().flatten() {
        if let Ok(Some(commit)) = found(&pin["stateRoot"]) {
            pin["commit"] = json!(commit);
        }
    }
}

/// The state root of the specification `spec/` holds at `commit`, read through git under `tree`:
/// none where it does not read or its references do not resolve.
fn root_at(tree: &Path, commit: &str) -> Option<String> {
    state_root(&GitCommand::default().spec_files_at(tree, commit).ok()?)
}
