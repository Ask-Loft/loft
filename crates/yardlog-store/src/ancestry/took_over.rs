//! Whether a base branch took over the commits of a Yard Log's own branch unchanged, as a
//! fast-forward does.

use std::path::Path;

use super::calls::Arrival;
use crate::YardStoreError;
use crate::git::{RootFile, YardGit};

/// An Assembly's head as git is asked of it: its branch, named in full so that no tag of its name
/// stands for it, and the head that the cycle under way recorded at its start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heads<'a> {
    pub branch: &'a str,
    pub recorded: Option<&'a str>,
}

impl YardGit {
    /// Where the base branch `base` took over unchanged the commits of the branch whose Yard Log
    /// has the root `root`, as a fast-forward does, the newest commit that both it and the head
    /// hold. The head is the branch of `heads`, or, where Yard Log never reached that or a later
    /// branch took its name, the one its cycle recorded; and `base` took the commits over where
    /// `arrival`, the commit that shows the merge ([`Self::own_merge`]), is one of the head's
    /// first-parent chain, and is no merge commit or one the recorded head already holds. None where
    /// it is not of that chain, as where a merge commit or a squash merged the branch, even where
    /// the head reaches the merge commit through a merge of `base` back into it; none where the head
    /// took over the merge commit itself after the recorded head; and none where Yard Log reached
    /// neither head, or a later branch has the name and no head was recorded.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no commit and
    /// time, or no commit.
    pub fn took_over(
        &self,
        dir: &Path,
        base: &str,
        heads: &Heads,
        root: &RootFile,
        arrival: &Arrival,
    ) -> Result<Option<String>, YardStoreError> {
        let Some((head, own)) = self.standing(dir, base, heads, root, arrival)? else {
            return Ok(None);
        };
        let of_its_chain = own.commit == arrival.commit || self.leads_to(dir, arrival, head)?;
        if !of_its_chain || !self.unmerged(dir, arrival, heads.recorded)? {
            return Ok(None);
        }
        let both = self.merge_base(dir, base, head)?;
        Ok(Some(both.unwrap_or_else(|| arrival.commit.clone())))
    }

    /// The first of `heads` that Yard Log reached and that is no later branch of its name, and the
    /// commit that brought Yard Log to it; none where there is none.
    fn standing<'a>(
        &self,
        dir: &Path,
        base: &str,
        heads: &Heads<'a>,
        root: &RootFile,
        arrival: &Arrival,
    ) -> Result<Option<(&'a str, Arrival)>, YardStoreError> {
        if let Some(own) = self.reached(dir, heads.branch, root)? {
            let brought = self.reached(dir, base, root)?;
            let is_later = match brought.as_ref().and_then(|commit| commit.parents.first()) {
                Some(before) => {
                    let named = self.own((dir, root), heads.branch, before)?;
                    self.is_later(&named, base, &arrival.commit)?
                }
                None => false,
            };
            if !is_later {
                return Ok(Some((heads.branch, own)));
            }
        }
        let Some(recorded) = heads.recorded else {
            return Ok(None);
        };
        let own = self.reached(dir, recorded, root)?;
        Ok(own.map(|own| (recorded, own)))
    }

    /// Whether `commit`, which has a parent, is one of `head`'s first-parent chain; no for one that
    /// has none.
    fn leads_to(&self, dir: &Path, commit: &Arrival, head: &str) -> Result<bool, YardStoreError> {
        let Some(before) = commit.parents.first() else {
            return Ok(false);
        };
        let since = self.chain(dir, before, head)?;
        Ok(since.iter().any(|own| own.commit == commit.commit))
    }

    /// Whether `arrival`, a commit of both a base branch's first-parent chain and a head's, came to
    /// the base branch with the head's commits: it is no merge commit, or the head `recorded`
    /// before the base branch took it over already holds it.
    fn unmerged(
        &self,
        dir: &Path,
        arrival: &Arrival,
        recorded: Option<&str>,
    ) -> Result<bool, YardStoreError> {
        if !arrival.is_merge() {
            return Ok(true);
        }
        let Some(recorded) = recorded else {
            return Ok(false);
        };
        self.reaches(dir, recorded, &arrival.commit)
    }
}
