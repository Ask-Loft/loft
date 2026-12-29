//! Where the branch stands against its base as git last fetched it (the Feature "Follow the
//! base"), from what [`crate::git`] answers: the base read from the remote-tracking branch that
//! the local base branch tracks, else from the local base branch, else from the remote-tracking
//! branch the base names; where the head left it; the
//! commits the head made since; the commits that base holds since, which the head lacks, or only
//! how many they are; the commits between two of its commits; and the commit a revision names
//! now. Nothing is fetched.

use std::path::Path;

use yardlog::record::assembly::Commit;

use crate::YardStoreError;
use crate::git::{COUNT, VERIFY, YardGit};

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
    /// remote git's configuration names; else the local branch; else the remote-tracking branch
    /// `base` names, as an opening of Yard Log takes it.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn fetched_base(&self, dir: &Path, base: &str) -> Result<String, YardStoreError> {
        match self.tracked_remote(dir, base)? {
            Some((remote, branch)) => Ok(format!("refs/remotes/{remote}/{branch}")),
            None => self.reference_of(dir, base),
        }
    }

    /// The remote, and its branch, that the local branch `base` tracks, where it tracks a branch of
    /// a remote git's configuration names: its upstream split after the longest start that names
    /// such a remote, since git lets a remote's name hold `/`, as `team/origin` does.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn tracked_remote(
        &self,
        dir: &Path,
        base: &str,
    ) -> Result<Option<(String, String)>, YardStoreError> {
        let Some(upstream) = self.upstream(dir, base)? else {
            return Ok(None);
        };
        for (at, _) in upstream.rmatch_indices('/') {
            let (remote, branch) = (&upstream[..at], &upstream[at + 1..]);
            if !remote.is_empty() && !branch.is_empty() && self.is_remote(dir, remote)? {
                return Ok(Some((remote.to_owned(), branch.to_owned())));
            }
        }
        Ok(None)
    }

    /// The full id of the commit the revision `revision` names now, such as a branch, a tag, an
    /// abbreviated id or `FETCH_HEAD`, so that what it named is kept as it is when the revision
    /// moves on: none where it names no commit git holds, names a tree or a blob, or would read as
    /// an option.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn commit_of(&self, dir: &Path, revision: &str) -> Result<Option<String>, YardStoreError> {
        if revision.is_empty() || revision.starts_with('-') {
            return Ok(None);
        }
        let peeled = format!("{revision}^{{commit}}");
        let call: Vec<&str> = VERIFY.into_iter().chain([peeled.as_str()]).collect();
        self.found(dir, &call)
    }

    /// The base branch `base` as git last fetched it, by its full reference name, with the commit
    /// where the worktree's head left it: none where that base names no commit git holds, or
    /// shares no history with the head.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn fetched_merge_base(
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
        let Some(fork) = self.fetched_merge_base(dir, base)? else {
            return Ok(None);
        };
        self.moved(dir, fork)
    }

    /// Where the worktree's head stands against `fetched`, a base branch as git last fetched it by
    /// its full reference name, which the head left at the commit `left`, as
    /// [`Self::fetched_merge_base`] gives both: the commits that base holds since, which the head
    /// lacks. None where either names no commit git holds.
    ///
    /// # Errors
    ///
    /// git fails, cannot be run or prints what is no log.
    pub fn moved(
        &self,
        dir: &Path,
        (fetched, left): (String, String),
    ) -> Result<Option<Behind>, YardStoreError> {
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

    /// How many commits the base branch `base`, as git last fetched it, holds since the worktree's
    /// head left it, which the head lacks, counted with no file read. None where that base names no
    /// commit git holds, or shares no history with the head.
    ///
    /// # Errors
    ///
    /// git fails, cannot be run or prints what is no count.
    pub fn behind_by(&self, dir: &Path, base: &str) -> Result<Option<u64>, YardStoreError> {
        let Some((fetched, left)) = self.fetched_merge_base(dir, base)? else {
            return Ok(None);
        };
        let range = format!("{left}..{fetched}");
        let call: Vec<&str> = COUNT.into_iter().chain([range.as_str()]).collect();
        let Some(printed) = self.over_range(dir, &call)? else {
            return Ok(None);
        };
        let printed = String::from_utf8_lossy(&printed).trim_end().to_owned();
        printed
            .parse()
            .map(Some)
            .map_err(|_| YardStoreError::Answer {
                call: call.join(" "),
                answer: printed,
            })
    }
}
