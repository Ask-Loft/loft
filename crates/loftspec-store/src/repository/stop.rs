//! What a merge or a rebase stopped in the repository brings into the branch (the Feature "Follow
//! the base"): the commit a merge merges, or the one a rebase replays the branch onto, with the
//! commit the branch stood at before it, so that a guard can ask git whether the base holds what
//! the stop brings and the branch did not; the commit a rebase replays; and the paths git holds
//! as unmerged. A rebase's two sides are read from the files either backend keeps in git's own
//! directory, as the branch it rebases is.

use std::path::Path;
use std::{fs, io};

use loft_ports::git;

use super::{GIT_PATH, GitCommand, MERGE_HEAD, REBASE_HEAD, succeeded, text};
use crate::StoreError;

/// Where each backend of a stopped rebase keeps its files, as `rev-parse --git-path` is given
/// them: the commit it replays the branch onto in `onto`, and the one the branch stood at in
/// `orig-head`.
pub const REBASE_DIRS: [&str; 2] = ["rebase-merge", "rebase-apply"];

/// What a merge or a rebase stopped in the repository brings into the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bringing {
    /// The commit a merge merges, or the one a rebase replays the branch onto.
    pub brings: String,
    /// What the branch stood at before: `HEAD` during a merge, the commit a rebase started from.
    pub from: String,
    /// The commit a rebase replays as it stopped; none for a merge.
    pub replays: Option<String>,
    /// The paths git holds as unmerged, from the top level.
    pub unmerged: Vec<String>,
}

impl GitCommand {
    /// What the merge or the rebase stopped in the repository that holds `root` brings into the
    /// branch: none where neither is stopped, or where a rebase keeps its two sides in no file
    /// git's directory holds.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or a file of the rebase cannot be read.
    pub fn stopped_bringing(&self, root: &Path) -> Result<Option<Bringing>, StoreError> {
        let stopped = if let Some(replays) = self.named(root, &REBASE_HEAD)? {
            (self.rebase_sides(root)?).map(|(brings, from)| (brings, from, Some(replays)))
        } else {
            let merged = self.named(root, &MERGE_HEAD)?;
            merged.map(|brings| (brings, "HEAD".to_owned(), None))
        };
        let Some((brings, from, replays)) = stopped else {
            return Ok(None);
        };
        Ok(Some(Bringing {
            brings,
            from,
            replays,
            unmerged: self.unmerged(root, "")?,
        }))
    }

    /// The commit a `rev-parse -q --verify` call names, where it names one.
    fn named(&self, root: &Path, call: &[&str]) -> Result<Option<String>, StoreError> {
        let output = self.run(root, call)?;
        Ok(git::if_found(call, output)?.map(|out| text(&out)))
    }

    /// The commit a stopped rebase replays the branch onto and the one the branch stood at, from
    /// the files of whichever backend keeps them.
    fn rebase_sides(&self, root: &Path) -> Result<Option<(String, String)>, StoreError> {
        for dir in REBASE_DIRS {
            let call: Vec<&str> = GIT_PATH.into_iter().chain([dir]).collect();
            let at = root.join(text(&succeeded(&call, self.run(root, &call)?)?));
            let read = |name: &str| match fs::read_to_string(at.join(name)) {
                Ok(held) => Ok(Some(held.trim_end().to_owned())),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(StoreError::Git {
                    call: call.join(" "),
                    message: error.to_string(),
                }),
            };
            if let (Some(onto), Some(from)) = (read("onto")?, read("orig-head")?) {
                return Ok(Some((onto, from)));
            }
        }
        Ok(None)
    }
}
