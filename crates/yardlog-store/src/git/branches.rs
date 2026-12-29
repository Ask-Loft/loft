//! What git tells of a repository's branches: the base branch a command that opens Yard Log
//! records, which is the local branch a branch was cut from, by its own reflog or by the checkout
//! that the reflog of `HEAD` records, and whether that base names a local or a remote-tracking
//! branch of the repository; the remote-tracking branch the base is read from as git last fetched
//! it; which branch a branch tracks; and whether git's configuration names a remote.

use std::path::Path;

use super::{REFLOG, REFLOG_TIMES, SHOW_REF, UPSTREAM, YardGit, unnamed};
use crate::YardStoreError;

/// The base branch a command that opens Yard Log records, and whether the repository holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningBase {
    /// The branch the command names; else the local branch git says the branch was cut from;
    /// else the default the command gives.
    pub name: String,
    /// Whether `name` names a local branch, a remote-tracking branch such as `origin/develop`, or
    /// the branch `<remote>/<name>` of exactly one remote that git's configuration names, as
    /// `git switch <name>` would take it.
    pub known: bool,
}

/// The remote-tracking branch a base branch is read from, as git last fetched it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracking {
    /// The remote-tracking branch, short as git names it, such as `origin/develop`.
    pub short: String,
    /// The base's branch on the remote that holds it, as a pull names it, where git's
    /// configuration names that remote.
    pub branch: Option<String>,
}

/// The short name of each remote-tracking branch, such as `origin/develop`, one per line, sorted
/// by name; nothing where the repository holds none.
pub const REMOTE_BRANCHES: [&str; 3] = [
    "for-each-ref",
    "--format=%(refname:lstrip=2)",
    "refs/remotes/",
];

/// The subject git gives the reflog entry that created a branch, before what it was created from.
const CREATED_FROM: &str = "branch: Created from ";
/// What a branch was created from where `git switch -c` or `git branch` cut it from the commit
/// checked out, naming no branch.
const FROM_HEAD: &str = "HEAD";
/// The subject git gives the entry of the reflog of `HEAD` that a checkout writes, before the
/// branch or commit it moved from.
const MOVING_FROM: &str = "checkout: moving from ";
/// The start of git's message for a reference that has no reflog, as of an unborn branch.
const BAD_REVISION: &str = "fatal: bad revision";

/// The entries of a reflog, newest first, each as when it was written, in seconds, and its
/// subject.
type Timed = Vec<(u64, String)>;

impl YardGit {
    /// The base branch a command that opens the Yard Log of `branch` records: the one `named`
    /// gives; else the local branch git says `branch` was cut from; else `default`; and whether
    /// the repository holds it.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn opening_base(
        &self,
        dir: &Path,
        branch: &str,
        named: Option<&str>,
        default: &str,
    ) -> Result<OpeningBase, YardStoreError> {
        let name = match named {
            Some(named) => named.to_owned(),
            None => (self.cut_from(dir, branch)?).unwrap_or_else(|| default.to_owned()),
        };
        let known = self.names_branch(dir, &name)?;
        Ok(OpeningBase { name, known })
    }

    /// The local branch that `branch` was created from, as the oldest entry of its reflog names
    /// it; where that entry says it was created from `HEAD`, the local branch the reflog of
    /// `HEAD` says the checkout of `branch` moved from. None where neither names another local
    /// branch, such as a commit, or where the branch has no reflog.
    fn cut_from(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        let Some(subjects) = self.reflog(dir, &format!("refs/heads/{branch}"))? else {
            return Ok(None);
        };
        let from = subjects
            .lines()
            .next_back()
            .and_then(|oldest| oldest.strip_prefix(CREATED_FROM));
        match from {
            Some(FROM_HEAD) => self.checked_out_from(dir, branch),
            Some(from) => self.local_other_than(dir, from, branch),
            None => Ok(None),
        }
    }

    /// The local branch that the checkout of `branch` its creation wrote moved from, as the reflog
    /// of `HEAD` records it, `checkout: moving from <from> to <branch>`: of the checkouts of
    /// `branch`, the oldest written no earlier than the second `branch` was created. An earlier one
    /// checked out a branch of that name deleted before; a later one checked `branch` out again,
    /// or out at all where `git branch <branch> HEAD` created it and a checkout came later. A
    /// branch deleted and cut again within the second its namesake was checked out reads as that
    /// one was cut, since the reflogs tell the two apart by the second alone. None where that
    /// checkout moved from a commit or from `branch` itself, or the reflog records no such
    /// checkout.
    fn checked_out_from(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        let created = self.timed_reflog(dir, &format!("refs/heads/{branch}"))?;
        let Some(cut) = created.and_then(|entries| entries.last().map(|(at, _)| *at)) else {
            return Ok(None);
        };
        let Some(moves) = self.timed_reflog(dir, FROM_HEAD)? else {
            return Ok(None);
        };
        let to = format!(" to {branch}");
        // The reflog is newest first, so the oldest checkout no earlier than the cut is the last.
        let from = (moves.iter())
            .filter(|(at, _)| *at >= cut)
            .filter_map(|(_, subject)| {
                (subject.strip_prefix(MOVING_FROM)?).strip_suffix(to.as_str())
            })
            .next_back();
        match from {
            Some(from) => self.local_other_than(dir, from, branch),
            None => Ok(None),
        }
    }

    /// `from`, where it names a local branch other than `branch`.
    fn local_other_than(
        &self,
        dir: &Path,
        from: &str,
        branch: &str,
    ) -> Result<Option<String>, YardStoreError> {
        if unnamed(from) || from == branch {
            return Ok(None);
        }
        Ok(self.is_local(dir, from)?.then(|| from.to_owned()))
    }

    /// The subject of each entry of the reflog of `reference`, newest first, one per line; none
    /// where the reference has no reflog.
    fn reflog(&self, dir: &Path, reference: &str) -> Result<Option<String>, YardStoreError> {
        self.printed_reflog(dir, &REFLOG, reference)
    }

    /// Each entry of the reflog of `reference`, newest first, with when it was written, in
    /// seconds, and its subject; none where the reference has no reflog.
    fn timed_reflog(&self, dir: &Path, reference: &str) -> Result<Option<Timed>, YardStoreError> {
        let printed = self.printed_reflog(dir, &REFLOG_TIMES, reference)?;
        Ok(printed.map(|printed| {
            (printed.lines())
                .filter_map(|line| {
                    let (_, entry) = line.split_once("@{")?;
                    let (at, subject) = entry.split_once("} ")?;
                    Some((at.parse().ok()?, subject.to_owned()))
                })
                .collect()
        }))
    }

    /// What the reflog call `shows`, completed by `reference`, prints; none where the reference
    /// has no reflog.
    fn printed_reflog(
        &self,
        dir: &Path,
        shows: &[&str],
        reference: &str,
    ) -> Result<Option<String>, YardStoreError> {
        let call: Vec<&str> = (shows.iter().copied()).chain([reference, "--"]).collect();
        let output = self.run(dir, &call)?;
        if output.status.code() == Some(128)
            && String::from_utf8_lossy(&output.stderr).starts_with(BAD_REVISION)
        {
            return Ok(None);
        }
        let printed = super::succeeded(&call, output)?;
        Ok(Some(String::from_utf8_lossy(&printed).into_owned()))
    }

    /// Whether `name` is a local branch of the repository.
    fn is_local(&self, dir: &Path, name: &str) -> Result<bool, YardStoreError> {
        let local = format!("refs/heads/{name}");
        let call: Vec<&str> = SHOW_REF.into_iter().chain([local.as_str()]).collect();
        self.yes(dir, &call)
    }

    /// Whether `name` names a branch of the repository: a local branch; a remote-tracking branch,
    /// such as `origin/develop`; or the branch `<remote>/<name>` of exactly one remote that git's
    /// configuration names, as `git switch <name>` would take it.
    fn names_branch(&self, dir: &Path, name: &str) -> Result<bool, YardStoreError> {
        if unnamed(name) {
            return Ok(false);
        }
        Ok(self.is_local(dir, name)? || self.remote_tracking(dir, name)?.is_some())
    }

    /// The remote-tracking branch the base branch `base` is read from as git last fetched it: the
    /// one the local branch `base` tracks, where it tracks a branch of a remote git's
    /// configuration names; else, where no local branch is named `base`, the remote-tracking
    /// branch `base` names, as [`Self::opening_base`] takes it. None where the base is read from
    /// its local branch, which the repository may lack.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn tracking(&self, dir: &Path, base: &str) -> Result<Option<Tracking>, YardStoreError> {
        if unnamed(base) {
            return Ok(None);
        }
        if self.is_local(dir, base)? {
            let Some(upstream) = self.local_upstream(dir, base)? else {
                return Ok(None);
            };
            let remote = self.remote_of(dir, &upstream)?;
            return Ok(remote.map(|(_, branch)| Tracking {
                short: upstream,
                branch: Some(branch),
            }));
        }
        let Some(short) = self.remote_tracking(dir, base)? else {
            return Ok(None);
        };
        let branch = self.remote_of(dir, &short)?.map(|(_, branch)| branch);
        Ok(Some(Tracking { short, branch }))
    }

    /// The remote, and its branch, that the remote-tracking branch `short` names: split after the
    /// longest start that names a remote git's configuration names, since git lets a remote's name
    /// hold `/`, as `team/origin` does; none where no start names one.
    fn remote_of(
        &self,
        dir: &Path,
        short: &str,
    ) -> Result<Option<(String, String)>, YardStoreError> {
        for (at, _) in short.rmatch_indices('/') {
            let (remote, branch) = (&short[..at], &short[at + 1..]);
            if !remote.is_empty() && !branch.is_empty() && self.is_remote(dir, remote)? {
                return Ok(Some((remote.to_owned(), branch.to_owned())));
            }
        }
        Ok(None)
    }

    /// The remote-tracking branch that `name` names, short as git names it: `name` itself, where
    /// it is one, such as `origin/develop`; else `<remote>/<name>`, where exactly one remote that
    /// git's configuration names has it, as `git switch <name>` would take it. None for a remote's
    /// `HEAD`, which points at one of its branches and is none itself.
    fn remote_tracking(&self, dir: &Path, name: &str) -> Result<Option<String>, YardStoreError> {
        if name.rsplit('/').next() == Some(FROM_HEAD) {
            return Ok(None);
        }
        let printed = super::succeeded(&REMOTE_BRANCHES, self.run(dir, &REMOTE_BRANCHES)?)?;
        let tracking = String::from_utf8_lossy(&printed).into_owned();
        if tracking.lines().any(|each| each == name) {
            return Ok(Some(name.to_owned()));
        }
        let suffix = format!("/{name}");
        let mut found = Vec::new();
        for each in tracking.lines() {
            let Some(remote) = each.strip_suffix(suffix.as_str()) else {
                continue;
            };
            if !remote.is_empty() && self.is_remote(dir, remote)? {
                found.push(each.to_owned());
            }
        }
        Ok(found.pop().filter(|_| found.is_empty()))
    }

    /// The branch that the local branch `branch` tracks as its upstream, short as git names it,
    /// such as `origin/develop` for a remote's branch or `main` for a local one; none where it
    /// tracks none or is no local branch. Only a local branch is asked, since `for-each-ref` also
    /// lists the branches below a name no local branch holds, such as `feature/lend` for
    /// `feature`, and would give the upstream of one of them.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn upstream(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        if !self.is_local(dir, branch)? {
            return Ok(None);
        }
        self.local_upstream(dir, branch)
    }

    /// The branch that `branch`, a local branch, tracks as its upstream, short as git names it;
    /// none where it tracks none.
    fn local_upstream(&self, dir: &Path, branch: &str) -> Result<Option<String>, YardStoreError> {
        let reference = format!("refs/heads/{branch}");
        let call: Vec<&str> = UPSTREAM.into_iter().chain([reference.as_str()]).collect();
        let upstream = self.line(dir, &call)?;
        Ok((!upstream.is_empty()).then_some(upstream))
    }

    /// Whether git's configuration names `name` as a remote, by the address it gives it.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run.
    pub fn is_remote(&self, dir: &Path, name: &str) -> Result<bool, YardStoreError> {
        Ok(self.value(dir, &format!("remote.{name}.url"))?.is_some())
    }
}
