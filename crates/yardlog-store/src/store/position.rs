//! Where the branch stands in git, saved as `git.yaml` by a write of its Yard Log (the Feature
//! "Keep the branch's position in git"): only by a write that records an Act, only for the branch
//! the worktree is on, only once the branch has a commit, and only where the position differs
//! from the one the file holds. Where git fails, the file is left as it is and the write goes on.

use loft_ports::journal::Changes;
use yardlog::YardLog;
use yardlog::codec::position::{self, Kept, Position};

use super::YardStore;
use crate::git::YardGit;

impl YardStore {
    /// Puts into `changes` the `git.yaml` of where the branch stands, as `git` answers, as `next`
    /// is written from Yard Log at the revision `before`, and gives its bytes; none where the write
    /// saves none. The cheap checks come first, and git is asked only where they pass.
    pub(super) fn save_position(
        &self,
        git: &YardGit,
        changes: &mut Changes,
        before: u64,
        next: &YardLog,
    ) -> Option<Vec<u8>> {
        // Each Act raises the revision, and a write that records none leaves it as it was.
        if next.root.revision <= before
            || self.place.checked_out.as_deref() != Some(self.branch.as_str())
        {
            return None;
        }
        let held = match self.folder.read(position::FILE).ok()? {
            None => None,
            Some(bytes) => match position::read(&bytes) {
                Ok(Kept::Other(_)) => return None,
                Ok(Kept::Position(held, _)) => Some(held),
                Err(_) => None,
            },
        };
        let tree = self.tree();
        let position = Position {
            branch: self.branch.clone(),
            head: git.head(tree).ok()??,
            base: next.root.base.clone(),
            // The local branch, never its remote-tracking one.
            merge_base: git
                .merge_base(tree, "HEAD", &format!("refs/heads/{}", next.root.base))
                .ok()?,
        };
        if held.as_ref() == Some(&position) {
            return None;
        }
        let at = next.root.acts.last()?.at;
        let bytes = position::write(&position, at).into_bytes();
        changes
            .write
            .insert(self.folder.rel_path(position::FILE), bytes.clone());
        Some(bytes)
    }
}
