//! The references of a repository as the git simulator scripts them for Yard Client: each
//! branch's reflog and the reflog of `HEAD`, the local branches, the branch each tracks, and the
//! remote-tracking branches.

use super::{GitScenario, Reply, Repository};

impl GitScenario {
    /// The same repository, in which `branch`'s reflog holds an entry for each of `subjects`,
    /// newest first; with none, its reflog is empty.
    #[must_use]
    pub fn with_reflog(mut self, branch: &str, subjects: &[&str]) -> Self {
        self.repository_mut().yard.reflogs.insert(
            branch.to_owned(),
            subjects.iter().map(|&subject| subject.to_owned()).collect(),
        );
        self
    }

    /// The same repository, in which each entry of `branch`'s reflog was written at `at` seconds.
    #[must_use]
    pub fn with_reflog_at(mut self, branch: &str, at: u64) -> Self {
        (self.repository_mut().yard.reflog_at).insert(branch.to_owned(), at);
        self
    }

    /// The same repository, holding the local branch `branch` beside the one checked out, where
    /// it is neither that one nor held already.
    #[must_use]
    pub fn with_branch(mut self, branch: &str) -> Self {
        let repository = self.repository_mut();
        if !held(repository, branch) {
            repository.yard.branches.push(branch.to_owned());
        }
        self
    }

    /// The same repository, holding the remote-tracking branch `branch`, named short as git names
    /// it, such as `origin/develop`.
    #[must_use]
    pub fn with_remote_branch(mut self, branch: &str) -> Self {
        let tracking = &mut self.repository_mut().yard.remote_branches;
        if !tracking.iter().any(|each| each == branch) {
            tracking.push(branch.to_owned());
            tracking.sort();
        }
        self
    }

    /// The same repository, in which the local branch `branch` tracks `upstream`, named short as
    /// git names it, such as `origin/develop` for a remote's branch or `main` for a local one.
    /// A `branch` other than the one checked out is held beside it.
    #[must_use]
    pub fn tracking(self, branch: &str, upstream: &str) -> Self {
        let mut tracked = self.with_branch(branch);
        tracked
            .repository_mut()
            .yard
            .upstreams
            .insert(branch.to_owned(), upstream.to_owned());
        tracked
    }

    /// The same repository, whose checked-out branch was created from `from` with
    /// `git switch -c`, and in which `from` is a local branch.
    #[must_use]
    pub fn cut_from(mut self, from: &str) -> Self {
        let branch = self.repository_mut().branch.clone().unwrap_or_default();
        let subject = format!("branch: Created from {from}");
        self.with_branch(from)
            .with_reflog(&branch, &[subject.as_str()])
    }

    /// The same repository, whose checked-out branch `git switch -c` created from `HEAD` while the
    /// local branch `from` was checked out, as the branch's reflog and the reflog of `HEAD` record
    /// it.
    #[must_use]
    pub fn checked_out_from(mut self, from: &str) -> Self {
        let branch = self.repository_mut().branch.clone().unwrap_or_default();
        let checkout = format!("checkout: moving from {from} to {branch}");
        self.with_branch(from)
            .with_reflog(&branch, &["branch: Created from HEAD"])
            .with_head_reflog(&[checkout.as_str()])
    }
}

/// The local branch `refs/heads/<branch>` names: the one checked out or one the scenario holds
/// beside it.
pub(super) fn local<'a>(repository: &Repository, reference: &'a str) -> Option<&'a str> {
    reference
        .strip_prefix("refs/heads/")
        .filter(|branch| held(repository, branch))
}

/// Whether a full reference name names a branch the scenario holds: a local branch, or a
/// remote-tracking one under `refs/remotes/`.
pub(super) fn exists(repository: &Repository, reference: &str) -> bool {
    let remote = reference
        .strip_prefix("refs/remotes/")
        .is_some_and(|branch| {
            (repository.yard.remote_branches)
                .iter()
                .any(|each| each == branch)
        });
    remote || local(repository, reference).is_some()
}

/// Whether `branch` is a local branch of the repository: the one checked out or one the scenario
/// holds beside it.
fn held(repository: &Repository, branch: &str) -> bool {
    repository.branch.as_deref() == Some(branch)
        || repository.yard.branches.iter().any(|each| each == branch)
}

/// What `for-each-ref --format=%(refname:lstrip=2) refs/remotes/` prints: the short name of each
/// remote-tracking branch, sorted, each on a line.
pub(super) fn remote_branches(repository: &Repository) -> Reply {
    let tracking = &repository.yard.remote_branches;
    Reply::ok(
        tracking
            .iter()
            .flat_map(|branch| [branch.as_str(), "\n"])
            .collect::<String>(),
    )
}

/// What `reflog show --format=%gs <reference> --` prints: the subject of each entry of a branch's
/// reflog, or of the reflog of `HEAD`, newest first, or git's `bad revision` where the scenario
/// gives none; `timed`, what `reflog show --date=unix --format=%gd %gs <reference> --` prints, each
/// subject after `<name>@{<seconds>} `, the name `HEAD` or the branch's.
pub(super) fn reflog(repository: &Repository, reference: &str, timed: bool) -> Reply {
    let line = |name: &str, at: u64, subject: &str| {
        if timed {
            format!("{name}@{{{at}}} {subject}\n")
        } else {
            format!("{subject}\n")
        }
    };
    let printed: Option<String> = if reference == "HEAD" {
        let head = &repository.head.reflog;
        (!head.is_empty()).then(|| {
            (head.iter())
                .map(|entry| line(reference, entry.at, &entry.subject))
                .collect()
        })
    } else {
        let branch = reference.strip_prefix("refs/heads/");
        branch.and_then(|branch| {
            let subjects = repository.yard.reflogs.get(branch)?;
            let at = (repository.yard.reflog_at.get(branch).copied())
                .or_else(|| repository.head.reflog.last().map(|oldest| oldest.at))
                .unwrap_or_default();
            Some(
                subjects
                    .iter()
                    .map(|subject| line(branch, at, subject))
                    .collect(),
            )
        })
    };
    match printed {
        Some(printed) => Reply::ok(printed),
        None => Reply::fail(128, format!("fatal: bad revision '{reference}'\n")),
    }
}
