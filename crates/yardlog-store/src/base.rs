//! Where the branch stands against its base as git last fetched it (the Feature "Follow the
//! base"), from what [`crate::git`] answers: the base read from the remote-tracking branch that
//! the local base branch tracks, else from the local base branch; where the head left it; the
//! commits the head made since; the commits that base holds since, which the head lacks; and the
//! commits between two of its commits. Nothing is fetched.

use std::path::Path;

use yardlog::record::assembly::Commit;

use crate::YardStoreError;
use crate::git::YardGit;

/// Where the head stands against a base branch as git last fetched it: that base by its full
/// reference name, the commit it names, the commit where the head left it, and the commits the
/// base holds since, which the head lacks, oldest first, each with the files it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behind {
    pub base: String,
    /// The newest of `commits`, or the merge base itself where the base holds none since.
    pub tip: String,
    pub merge_base: String,
    pub commits: Vec<Commit>,
}

impl YardGit {
    /// The base branch `base` as git last fetched it, by its full reference name: the
    /// remote-tracking branch that the local branch `base` tracks, where it tracks a branch of a
    /// remote git's configuration names, else the local branch.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn fetched_base(&self, dir: &Path, base: &str) -> Result<String, YardStoreError> {
        if let Some(upstream) = self.upstream(dir, base)?
            && let Some((remote, _)) = upstream.split_once('/')
            && self.is_remote(dir, remote)?
        {
            return Ok(format!("refs/remotes/{upstream}"));
        }
        Ok(format!("refs/heads/{base}"))
    }

    /// The base branch `base` as git last fetched it, by its full reference name, with the commit
    /// where the worktree's head left it: none where that base names no commit git holds, or
    /// shares no history with the head.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub(crate) fn fetched_merge_base(
        &self,
        dir: &Path,
        base: &str,
    ) -> Result<Option<(String, String)>, YardStoreError> {
        let fetched = self.fetched_base(dir, base)?;
        let left = self.merge_base_with(dir, &fetched)?;
        Ok(left.map(|left| (fetched, left)))
    }

    /// The commits the worktree's head reaches that the base branch `base`, as git last fetched
    /// it, lacks, oldest first: those made since the head left it. None where that base names no
    /// commit git holds, or shares no history with the head.
    ///
    /// # Errors
    ///
    /// git fails, cannot be run or prints what is no log.
    pub fn ahead_of(&self, dir: &Path, base: &str) -> Result<Option<Vec<Commit>>, YardStoreError> {
        let Some((_, left)) = self.fetched_merge_base(dir, base)? else {
            return Ok(None);
        };
        if self.head(dir)?.as_deref() == Some(left.as_str()) {
            return Ok(Some(Vec::new()));
        }
        self.commits(dir, Some(&left))
    }

    /// The commits the commit `to` reaches that the commit `from` does not, oldest first, each with
    /// the files it changed, such as those of a move of the base up to one of its commits, or those
    /// a rebase brought between two merge bases; none where either names no commit git holds.
    ///
    /// # Errors
    ///
    /// git fails, cannot be run or prints what is no log.
    pub fn between(
        &self,
        dir: &Path,
        (from, to): (&str, &str),
    ) -> Result<Option<Vec<Commit>>, YardStoreError> {
        self.log(dir, Some(from), to)
    }

    /// Where the worktree's head stands against the base branch `base` as git last fetched it:
    /// the commits that base holds since the head left it, which the head lacks. None where that
    /// base names no commit git holds, or shares no history with the head.
    ///
    /// # Errors
    ///
    /// git fails, cannot be run or prints what is no log.
    pub fn behind(&self, dir: &Path, base: &str) -> Result<Option<Behind>, YardStoreError> {
        let Some((fetched, left)) = self.fetched_merge_base(dir, base)? else {
            return Ok(None);
        };
        let commits = self.log(dir, Some(&left), &fetched)?;
        Ok(commits.map(|commits| Behind {
            base: fetched,
            tip: commits
                .last()
                .map_or_else(|| left.clone(), |commit| commit.hash.clone()),
            merge_base: left,
            commits,
        }))
    }
}
