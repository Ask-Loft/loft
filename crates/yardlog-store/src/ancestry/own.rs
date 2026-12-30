//! Which commit of a base branch merged a Yard Log's own branch, and which commits are that branch's
//! own: a branch cut from it may have been merged first and brought Yard Log in, it may stand on
//! commits of the base branch, as after a rebase, and a later branch may have taken its name.

use std::path::Path;

use super::calls::Arrival;
use crate::YardStoreError;
use crate::git::{CREATED_FROM, RootFile, YardGit};

/// How git starts the reflog entry of each command that may take a branch over from another
/// reference, which the entry then names as the command did.
const TAKES: [&str; 6] = [
    CREATED_FROM,
    "branch: Reset to ",
    "reset: moving to ",
    "merge ",
    "pull ",
    "fetch ",
];

/// A Yard Log's own branch as the repository of `dir` tells of it, beside the commit its base branch
/// was at before Yard Log came.
pub(super) struct Own<'a> {
    dir: &'a Path,
    root: &'a RootFile,
    /// The branch, named in full.
    branch: &'a str,
    before: &'a str,
    /// The commits of the branch's first-parent chain that `before` does not reach, then each that
    /// its reflog says its tip once was, both newest first; none where it is no local branch.
    commits: Vec<String>,
    /// How many of `commits` are of that chain.
    made: usize,
}

impl Own<'_> {
    /// The commits of the branch that `merge` merged into the line of its first parent, those it only
    /// stands on among them.
    fn merged_with(&self, merge: &Arrival) -> Vec<String> {
        let merged = merge.parents.iter().skip(1);
        let own = merged.filter(|parent| self.commits.contains(parent));
        own.cloned().collect()
    }

    /// Whether `moved`, an entry of the branch's reflog, names the remote's copy of the branch as what
    /// it was made from, reset to, merged, pulled or fetched.
    fn took_its_copy(&self, moved: &str) -> bool {
        let name = self.branch.strip_prefix("refs/heads/");
        let name = name.unwrap_or(self.branch);
        let named = |word: &str| {
            let remote = word.strip_suffix(name);
            remote.is_some_and(|remote| remote.is_empty() || remote.ends_with('/'))
        };
        TAKES.iter().any(|start| moved.starts_with(start)) && moved.split([' ', ':']).any(named)
    }
}

impl YardGit {
    /// The commit of `base`'s first-parent chain that merged the local branch `branch`, whose Yard
    /// Log has the root `root`; none where `base` does not hold that root now ([`Self::holds`]), and
    /// where `branch` was not merged, as where a branch cut from it was merged first and brought
    /// Yard Log in.
    ///
    /// It is the first commit, from the one that brought Yard Log in on, that shows it: a merge
    /// commit that merged a commit of `branch`'s own, or a commit with one parent that changed Yard
    /// Log, as a squash, a rebase or a fast-forward leaves. The commit that brought Yard Log in also
    /// shows it where all the work of `branch` came with it, as with a copy the forge rebased. A
    /// branch's own commits are those of its first-parent chain and, as it may have been amended or
    /// moved since, each that its reflog says its tip once was, less those it only stands on: Yard
    /// Log was written on no line of commits that leads to such a one. Where none shows it, though
    /// `base` holds all the work of `branch`, it is the last that merged a commit of `branch`, one it
    /// only stands on included, else the last that changed Yard Log; the latter also where `branch`
    /// is no local branch, or a later one of its name, as git does not tell then whose commits came.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no commit and
    /// time.
    pub fn own_merge(
        &self,
        dir: &Path,
        base: &str,
        branch: &str,
        root: &RootFile,
    ) -> Result<Option<Arrival>, YardStoreError> {
        if !self.holds(dir, base, root)? {
            return Ok(None);
        }
        let Some(brought) = self.reached(dir, base, root)? else {
            return Ok(None);
        };
        let Some(before) = brought.parents.first().filter(|_| brought.is_merge()) else {
            return Ok(Some(brought));
        };
        let branch = format!("refs/heads/{branch}");
        let own = self.own((dir, root), &branch, before)?;
        let all_came = own.made > 0 && self.holds_work(&own, &brought.commit)?;
        if all_came || self.merged_work(&own, &brought)? {
            return Ok(Some(brought));
        }
        let changed = self.changed(dir, before, base, root)?;
        let changed = |commit: &Arrival| changed.contains(&commit.commit);
        let since = self.chain(dir, before, base)?;
        for commit in since.iter().rev() {
            if !commit.is_merge() && changed(commit) || self.merged_work(&own, commit)? {
                return Ok(Some(commit.clone()));
            }
        }
        let is_later = self.is_later(&own, base, &brought.commit)?;
        if !is_later && !self.holds_work(&own, base)? {
            return Ok(None);
        }
        let merged = |commit: &Arrival| !is_later && !own.merged_with(commit).is_empty();
        let merge = since.iter().find(|commit| merged(commit));
        let last = || since.iter().find(|commit| changed(commit));
        Ok(merge.or_else(last).cloned())
    }

    /// The branch named in full `branch`, whose Yard Log has the root `root`, in the repository of
    /// `dir`, whose base branch was at `before` before that Yard Log came to it.
    pub(super) fn own<'a>(
        &self,
        (dir, root): (&'a Path, &'a RootFile),
        branch: &'a str,
        before: &'a str,
    ) -> Result<Own<'a>, YardStoreError> {
        let chain = self.chain(dir, before, branch)?.into_iter();
        let mut commits: Vec<String> = chain.map(|commit| commit.commit).collect();
        let made = commits.len();
        commits.extend(self.past_tips(dir, branch)?);
        Ok(Own {
            dir,
            root,
            branch,
            before,
            commits,
            made,
        })
    }

    /// Whether `merge` is a merge commit that merged work of the branch `own`: a commit of its own
    /// whose line wrote Yard Log ([`Self::wrote`]).
    fn merged_work(&self, own: &Own, merge: &Arrival) -> Result<bool, YardStoreError> {
        for commit in own.merged_with(merge) {
            if self.wrote(own, &commit)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether Yard Log was written on the line of first parents that ends at `tip`, by a commit
    /// with one parent that the base branch lacked before Yard Log came, or on that of a commit of
    /// the branch `own` that a merge commit of such a line merged. A line that only got Yard Log
    /// with a merge of another branch, as the base branch did, holds no work of the branch.
    fn wrote(&self, own: &Own, tip: &str) -> Result<bool, YardStoreError> {
        let (mut pending, mut asked) = (vec![tip.to_owned()], Vec::new());
        while let Some(tip) = pending.pop() {
            if asked.contains(&tip) {
                continue;
            }
            let (line, wrote) = self.line_to(own, own.before, &tip)?;
            if wrote {
                return Ok(true);
            }
            pending.extend(line.iter().flat_map(|commit| own.merged_with(commit)));
            asked.push(tip);
        }
        Ok(false)
    }

    /// The commits of the line of first parents that ends at `tip` and that `other` does not reach,
    /// newest first, and whether one of them with one parent changed the Yard Log of `own`.
    fn line_to(
        &self,
        own: &Own,
        other: &str,
        tip: &str,
    ) -> Result<(Vec<Arrival>, bool), YardStoreError> {
        let changed = self.changed(own.dir, other, tip, own.root)?;
        let line = self.chain(own.dir, other, tip)?;
        let mut single = line.iter().filter(|commit| !commit.is_merge());
        let wrote = single.any(|commit| changed.contains(&commit.commit));
        Ok((line, wrote))
    }

    /// Whether `base` holds all the work of the branch `own`: every commit of it now, or none of its
    /// first-parent chain since Yard Log came though `base` holds the same change as each, as where
    /// the forge rebased its copy of the branch before it merged that. Where it holds some of them
    /// alone, they came with a branch cut from it. Yes for what is no local branch.
    fn holds_work(&self, own: &Own, base: &str) -> Result<bool, YardStoreError> {
        let missing = self.chain(own.dir, base, own.branch)?.len();
        let unmatched = || self.unmatched(own.dir, base, own.branch);
        Ok(missing == 0 || missing == own.made && unmatched()? == 0)
    }

    /// Whether what goes by the name of the branch `own` is no local branch, or a later one than the
    /// branch whose Yard Log this is, which `arrival` brought or merged into `base`: its tip does
    /// not hold that Yard Log, or its reflog tells that it was cut from a commit `base` holds, to
    /// which a merge, a squash or a fast-forward had already brought that, and no more of the
    /// branch's work came to it since. Not one whose reflog names the remote's copy of the branch.
    /// A reflog need not name that, as after a pull that names no branch.
    pub(super) fn is_later(
        &self,
        own: &Own,
        base: &str,
        arrival: &str,
    ) -> Result<bool, YardStoreError> {
        if !self.holds(own.dir, own.branch, own.root)? {
            return Ok(true);
        }
        let moves = self.moves(own.dir, own.branch)?;
        let was_cut = (moves.last()).is_some_and(|oldest| oldest.starts_with(CREATED_FROM));
        if !was_cut || moves.iter().any(|moved| own.took_its_copy(moved)) {
            return Ok(false);
        }
        let Some(cut) = own.commits[own.made..].last() else {
            return Ok(false);
        };
        let brought = self.reaches(own.dir, cut, arrival)?
            || self.holds(own.dir, cut, own.root)? && !self.wrote(own, cut)?;
        Ok(brought && self.reaches(own.dir, base, cut)? && !self.came_since(own, base, cut)?)
    }

    /// Whether work of the branch `own` came to what goes by its name since `cut`, where that was
    /// made: its tip does not hold `cut`, as after a reset to a commit of the branch, or a commit of
    /// its line wrote Yard Log since, or merged a line that did and that `base` does not hold.
    fn came_since(&self, own: &Own, base: &str, cut: &str) -> Result<bool, YardStoreError> {
        if !self.reaches(own.dir, own.branch, cut)? {
            return Ok(true);
        }
        let (line, wrote) = self.line_to(own, cut, own.branch)?;
        if wrote {
            return Ok(true);
        }
        for merged in (line.iter()).flat_map(|commit| commit.parents.iter().skip(1)) {
            if !self.reaches(own.dir, base, merged)? && self.wrote(own, merged)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
