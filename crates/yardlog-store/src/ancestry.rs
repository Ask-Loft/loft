//! What git tells of how a Yard Log reached a branch and whose commits came with it: the commit
//! that brought it in, the commit that merged the branch it is the Yard Log of, which a branch cut
//! from that one may have come before and which may have been rewritten since, and whether a branch
//! took over the commits of that one unchanged, as a fast-forward does; and the calls it is asked
//! with, and how their answers read.

use std::path::Path;

use yardlog::Time;

use crate::YardStoreError;
use crate::git::{BAD_REVISION, RootFile, YardGit, no_revision};

/// The id, the committer time in seconds and the parents of the latest commit of a revision's
/// first-parent chain that brought a text into a path, completed by `-S` with the text, the
/// revision, `--` and the path; a merge counts as bringing what its first parent lacked. Exit 128
/// on `HEAD` before the first commit. No setting of git's log changes the answer: `-m` reads a
/// merge against its parents, in the way `log.diffMerges` says and in a git whose `--first-parent`
/// does not imply it; `--root` reads the first commit whatever `log.showRoot` says; `--no-follow`
/// keeps `log.follow` from another branch's Yard Log that the path is a copy of;
/// `--no-show-signature` keeps the check of a signature out of the line; and `--no-textconv`
/// searches the file itself.
pub const BROUGHT: [&str; 12] = [
    "-c",
    "log.diffMerges=separate",
    "log",
    "-1",
    "--first-parent",
    "-m",
    "--root",
    "--no-follow",
    "--no-show-signature",
    "--no-textconv",
    "--diff-filter=AM",
    "--format=%H %ct %P",
];
/// Each commit of a revision's first-parent chain that another does not reach, newest first, one
/// per line after its committer time in seconds and before its parents, completed by
/// `<another>..<revision>` and `--`; nothing where the other reaches the revision, and exit 128,
/// `bad revision`, where either is a name that names no commit.
pub const CHAIN: [&str; 4] = ["rev-list", "--first-parent", "--parents", "--timestamp"];
/// The id of each of those commits that changed a path, a merge read against its first parent,
/// completed by `<another>..<revision>`, `--` and the path; exit 128 as for [`CHAIN`].
pub const CHANGED: [&str; 2] = ["rev-list", "--first-parent"];
/// The id of each commit that was at the tip of a local branch, newest first, one per line, as its
/// reflog tells, completed by the branch's full name and `--`: nothing where the repository keeps
/// no reflog of it, and exit 128 as for [`CHAIN`] where it is no local branch.
pub const PAST_TIPS: [&str; 2] = ["rev-list", "-g"];
/// How many commits, merges aside, a revision holds and another does not, less each that makes the
/// same change as one that the other alone holds, completed by `<another>...<revision>` and `--`;
/// exit 128 as for [`CHAIN`].
pub const UNMATCHED: [&str; 5] = [
    "rev-list",
    "--count",
    "--cherry-pick",
    "--right-only",
    "--no-merges",
];
/// The newest commit two revisions both hold, completed by both; exit 1, with no message, where
/// they share no history.
pub const COMMON_COMMIT: [&str; 1] = ["merge-base"];
/// The starts of git's messages for a revision of [`BROUGHT`] that names no commit it holds: a
/// name, and a full commit id, which git looks up as an object, as a clone that never fetched the
/// commit a cycle recorded does.
const NO_REVISION: [&str; 2] = [BAD_REVISION, "fatal: bad object"];
/// The same for [`COMMON_COMMIT`], told of the first of its revisions that names no commit.
const NOT_AN_OBJECT: [&str; 2] = [
    "fatal: Not a valid object name",
    "fatal: Not a valid commit name",
];

/// The commit that brought Yard Log to a branch, or that merged the branch it is the Yard Log of:
/// when it was committed, and its parents, the first one first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub commit: String,
    pub at: Time,
    pub parents: Vec<String>,
}

impl Arrival {
    /// Whether it is a merge commit, which alone has a second parent.
    fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }

    /// Whether it is a merge commit that merged one of `commits`, by its id.
    fn merged(&self, commits: &[String]) -> bool {
        let mut merged = self.parents.iter().skip(1);
        merged.any(|parent| commits.contains(parent))
    }
}

/// An Assembly's head as git is asked of it: the revisions that may stand for it, the first one
/// that holds Yard Log deciding, and the head that the cycle under way recorded at its start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heads<'a> {
    pub names: &'a [&'a str],
    pub recorded: Option<&'a str>,
}

impl YardGit {
    /// The commit that brought the Yard Log whose root is `root` to `revision`, which holds it
    /// ([`Self::holds`]): the latest of its first-parent chain, so that a merge reverted and made
    /// again counts as the later one. None where no commit brought it, before the first commit, for
    /// a revision that names no commit git holds, or for one that would read as an option.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no commit and
    /// time.
    pub fn reached(
        &self,
        dir: &Path,
        revision: &str,
        root: &RootFile,
    ) -> Result<Option<Arrival>, YardStoreError> {
        if no_revision(revision) {
            return Ok(None);
        }
        let (key, path) = (format!("-S{}", root.key), root.pathspec());
        let call: Vec<&str> = BROUGHT
            .into_iter()
            .chain([key.as_str(), revision, "--", path.as_str()])
            .collect();
        let told = self.told(dir, &call, &NO_REVISION)?.unwrap_or_default();
        (told.lines().next())
            .map(|line| arrival(line).ok_or_else(|| no_arrival(&call, line)))
            .transpose()
    }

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
    /// moved since, each that its reflog says its tip once was. Where none shows it, though `base`
    /// holds all the work of `branch` or `branch` is no local branch, git does not tell whose
    /// commits came, and it is the last that changed Yard Log.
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
        let chain = self.chain(dir, before, &branch)?.into_iter();
        let mut own: Vec<String> = chain.map(|commit| commit.commit).collect();
        let made = own.len();
        if !brought.merged(&own) {
            own.extend(self.past_tips(dir, &branch)?);
        }
        // A branch that is no local one, or that made no commit since, tells of no work that came.
        let worked = made > 0;
        if brought.merged(&own) || worked && self.holds_work(dir, &brought.commit, &branch, made)? {
            return Ok(Some(brought));
        }
        let changed = self.changed(dir, before, base, root)?;
        let changed = |commit: &Arrival| changed.contains(&commit.commit);
        let since = self.chain(dir, before, base)?;
        let first = since
            .iter()
            .rev()
            .find(|commit| commit.merged(&own) || (!commit.is_merge() && changed(commit)));
        let merge = match first {
            None if self.holds_work(dir, base, &branch, made)? => {
                since.iter().find(|commit| changed(commit))
            }
            first => first,
        };
        Ok(merge.cloned())
    }

    /// Where the base branch `base` took over unchanged the commits of the branch whose Yard Log
    /// has the root `root`, as a fast-forward does, the newest commit that both it and the head
    /// hold: the first of `heads.names` that Yard Log reached stands for the head, and `base` took
    /// them over where `arrival`, the commit that shows the merge ([`Self::own_merge`]), is one of
    /// that head's first-parent chain, and is no merge commit or one the recorded head already
    /// holds. None where it is not of that chain, as where a merge commit or a squash merged the
    /// branch, even where the head reaches the merge commit through a merge of `base` back into it;
    /// none where the head took over the merge commit itself after the recorded head; and none
    /// where Yard Log reached none of the heads.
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
        for head in heads.names {
            let Some(own) = self.reached(dir, head, root)? else {
                continue;
            };
            let of_its_chain = own.commit == arrival.commit || self.leads_to(dir, arrival, head)?;
            if !of_its_chain || !self.unmerged(dir, arrival, heads.recorded)? {
                return Ok(None);
            }
            let both = self.merge_base(dir, base, head)?;
            return Ok(Some(both.unwrap_or_else(|| arrival.commit.clone())));
        }
        Ok(None)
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
        let both = self.merge_base(dir, &arrival.commit, recorded)?;
        Ok(both.as_ref() == Some(&arrival.commit))
    }

    /// The newest commit that both `one` and `other` hold, such as the commit of an Assembly's
    /// branch that its base branch took over; none where they share no history, where either
    /// names no commit git holds, or where either would read as an option.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails, cannot be run or prints what is no commit.
    pub fn merge_base(
        &self,
        dir: &Path,
        one: &str,
        other: &str,
    ) -> Result<Option<String>, YardStoreError> {
        if no_revision(one) || no_revision(other) {
            return Ok(None);
        }
        let call: Vec<&str> = COMMON_COMMIT.into_iter().chain([one, other]).collect();
        let Some(told) = self.told(dir, &call, &NOT_AN_OBJECT)? else {
            return Ok(None);
        };
        let commit = told.trim_end();
        if !is_commit(commit) {
            return Err(YardStoreError::Answer {
                call: call.join(" "),
                answer: format!("`{commit}` is no commit"),
            });
        }
        Ok(Some(commit.to_owned()))
    }

    /// Whether `base` holds all the work of `branch`, of whose first-parent chain `made` commits
    /// were not in `base` before Yard Log came: `base` holds every commit of it now, or holds none
    /// of those though it holds the same change as each, as where the forge rebased its copy of the
    /// branch before it merged that. Where it holds some of them alone, they came with a branch cut
    /// from it. Yes for what is no local branch.
    fn holds_work(
        &self,
        dir: &Path,
        base: &str,
        branch: &str,
        made: usize,
    ) -> Result<bool, YardStoreError> {
        let missing = self.chain(dir, base, branch)?.len();
        Ok(missing == 0 || missing == made && self.unmatched(dir, base, branch)? == 0)
    }

    /// The commits that were at the tip of the local branch named in full `branch`, as
    /// [`PAST_TIPS`] prints them; none where it is no branch.
    fn past_tips(&self, dir: &Path, branch: &str) -> Result<Vec<String>, YardStoreError> {
        let call: Vec<&str> = PAST_TIPS.into_iter().chain([branch, "--"]).collect();
        let told = self.told(dir, &call, &[BAD_REVISION])?.unwrap_or_default();
        Ok(told.lines().map(str::to_owned).collect())
    }

    /// How many commits of `revision` make a change that `other` lacks, as [`UNMATCHED`] counts
    /// them; none where either names no commit.
    fn unmatched(&self, dir: &Path, other: &str, revision: &str) -> Result<usize, YardStoreError> {
        let range = format!("{other}...{revision}");
        let call: Vec<&str> = (UNMATCHED.into_iter())
            .chain([range.as_str(), "--"])
            .collect();
        let Some(told) = self.told(dir, &call, &[BAD_REVISION])? else {
            return Ok(0);
        };
        (told.trim_end().parse()).map_err(|_| YardStoreError::Answer {
            call: call.join(" "),
            answer: format!("`{}` is no number of commits", told.trim_end()),
        })
    }

    /// The commits of `revision`'s first-parent chain that `other` does not reach, newest first, as
    /// [`CHAIN`] prints them; none where either is a name that names no commit. It is asked of a
    /// commit id only where git gave that id, or found Yard Log on that commit.
    fn chain(
        &self,
        dir: &Path,
        other: &str,
        revision: &str,
    ) -> Result<Vec<Arrival>, YardStoreError> {
        let range = format!("{other}..{revision}");
        let call: Vec<&str> = CHAIN.into_iter().chain([range.as_str(), "--"]).collect();
        let told = self.told(dir, &call, &[BAD_REVISION])?.unwrap_or_default();
        told.lines()
            .map(|line| listed(line).ok_or_else(|| no_arrival(&call, line)))
            .collect()
    }

    /// The ids of the commits of `revision`'s first-parent chain that `other` does not reach and
    /// that changed the root `root`, as [`CHANGED`] prints them; none where either is a name that
    /// names no commit, as for [`Self::chain`].
    fn changed(
        &self,
        dir: &Path,
        other: &str,
        revision: &str,
        root: &RootFile,
    ) -> Result<Vec<String>, YardStoreError> {
        let (range, path) = (format!("{other}..{revision}"), root.pathspec());
        let call: Vec<&str> = CHANGED
            .into_iter()
            .chain([range.as_str(), "--", path.as_str()])
            .collect();
        let told = self.told(dir, &call, &[BAD_REVISION])?.unwrap_or_default();
        Ok(told.lines().map(str::to_owned).collect())
    }
}

/// The commit a line of [`BROUGHT`] gives; none where it gives no commit and time.
fn arrival(line: &str) -> Option<Arrival> {
    let mut words = line.split_whitespace();
    let (commit, seconds) = (words.next()?, words.next()?);
    commit_made(commit, seconds, words)
}

/// The commit a line of [`CHAIN`] gives; none where it gives no commit and time.
fn listed(line: &str) -> Option<Arrival> {
    let mut words = line.split_whitespace();
    let (seconds, commit) = (words.next()?, words.next()?);
    commit_made(commit, seconds, words)
}

/// The commit whose id is `commit`, made at `seconds` on `parents`; none where git printed no id or
/// no time there.
fn commit_made<'a>(
    commit: &str,
    seconds: &str,
    parents: impl Iterator<Item = &'a str>,
) -> Option<Arrival> {
    let at = Time::from_unix_seconds(seconds.parse().ok()?).ok()?;
    is_commit(commit).then(|| Arrival {
        commit: commit.to_owned(),
        at,
        parents: parents.map(str::to_owned).collect(),
    })
}

/// Whether git printed `text` as the id of a commit.
fn is_commit(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The error of a `line` that git printed for `call` and that gives no commit and time.
fn no_arrival(call: &[&str], line: &str) -> YardStoreError {
    YardStoreError::Answer {
        call: call.join(" "),
        answer: format!("`{line}` is no commit and time in seconds"),
    }
}
