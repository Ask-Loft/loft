//! The names of an Assembly's base in its worktree, and the revision a shell call's command brings
//! where it is the base (the Feature "Follow the base"): one that names the base branch or the
//! remote-tracking branch it is read from, as every read of the base takes it, by its short or its
//! full name, with any suffix that names an ancestor, or the upstream of either; `FETCH_HEAD`
//! after a fetch of the same call that may bring the base; one the guard cannot read; any other
//! that git resolves to a commit the base as last fetched holds, or cannot say whether it does;
//! `FETCH_HEAD` or a commit's id whose commit holds that base, a later commit of the base; and,
//! by any name, a commit the local base branch holds where the base is read from a
//! remote-tracking branch. Only git's configuration, its branches and its commits are read.

use std::path::Path;

use yardlog::guards::{Integration, Unseen};
use yardlog_store::YardStoreError;
use yardlog_store::git::YardGit;

use crate::yard::session::consult::{Brings, Brought, Prior};

/// A revision a command brings where it is the base, the base as the command names it, and why
/// the guard cannot see before the call runs what that revision names, where it cannot.
pub(super) type Found = (String, String, Option<Unseen>);

/// The names of an Assembly's base in its worktree.
pub(super) struct Names<'a> {
    /// The base branch, as Yard Log records it.
    base: &'a str,
    /// The branch checked out.
    branch: &'a str,
    /// The remote-tracking branch the base is read from, short, where it is read from one: the
    /// one the local base tracks, else the one a base no local branch holds names.
    fetched: Option<String>,
    /// The base's branch on that remote, as a pull names it.
    remote_branch: Option<String>,
    /// The upstream of the branch checked out, short, where it tracks one.
    upstream: Option<String>,
}

impl<'a> Names<'a> {
    /// The names of the base `base` of the branch `branch` checked out in the worktree whose top
    /// is `tree`, as git gives them and as every read of the base takes them; git's reason where
    /// it cannot tell.
    pub(super) fn read(
        git: &YardGit,
        tree: &Path,
        (base, branch): (&'a str, &'a str),
    ) -> Result<Self, String> {
        let tracking = git
            .tracking(tree, base)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            base,
            branch,
            fetched: (tracking.as_ref()).map(|tracking| tracking.short.clone()),
            remote_branch: tracking.and_then(|tracking| tracking.branch),
            upstream: (git.upstream(tree, branch)).map_err(|error| error.to_string())?,
        })
    }

    /// The base as git last fetched it, by its full reference name.
    fn fetched_reference(&self) -> String {
        match &self.fetched {
            Some(fetched) => format!("refs/remotes/{fetched}"),
            None => format!("refs/heads/{}", self.base),
        }
    }

    /// The local base branch, by its full reference name, where the base is read from a
    /// remote-tracking branch, so that it may hold a commit the base as last fetched does not.
    fn local_reference(&self) -> Option<String> {
        let tracked = (self.fetched.as_deref()).is_some_and(|fetched| fetched != self.base);
        tracked.then(|| format!("refs/heads/{}", self.base))
    }

    /// Whether the branch named `short` is the base, local or as fetched.
    fn is_base(&self, short: &str) -> bool {
        short == self.base || self.fetched.as_deref() == Some(short)
    }

    /// The base by the name a refusal gives it where the command names it by no name of its own:
    /// as fetched, else the local base branch.
    fn as_fetched(&self) -> String {
        (self.fetched.clone()).unwrap_or_else(|| self.base.to_owned())
    }

    /// What `brings` brings where it is the base. A revision that names the base, or `FETCH_HEAD`
    /// where a fetch the same call runs first may bring the base, moves with that fetch, as with a
    /// pull's own; one the guard cannot read counts as the base; and any other is the base where
    /// git, asked in the worktree `tree`, resolves it to a commit the base as last fetched holds,
    /// or cannot say whether it does.
    pub(super) fn found(&self, resolves: (&YardGit, &Path), brings: &Brings) -> Option<Found> {
        let fetched = brings.prior.fetched.as_ref();
        let moved = fetched.map(|_| Unseen::Fetched);
        let named =
            (self.brought(&brings.brought)).or_else(|| self.fetch_head(&brings.brought, fetched?));
        if let Some((revision, base)) = named {
            return Some((revision, base, moved));
        }
        if brings.by == Integration::Pull {
            return None;
        }
        self.resolved(resolves, &brings.brought, &brings.prior)
    }

    /// The first revision of `brought` that names `FETCH_HEAD`, with any suffix, where the fetch
    /// run before it in the same call, which fetched `fetched`, may bring the base: one that names
    /// no branch of its own, or names the base's.
    fn fetch_head(&self, brought: &Brought, fetched: &Brought) -> Option<(String, String)> {
        let Brought::Revisions(words) = brought else {
            return None;
        };
        let brings_base = match fetched {
            Brought::Pulled(refspecs) => refspecs.iter().any(|spec| self.pulls(spec)),
            Brought::Upstream | Brought::Revisions(_) => true,
        };
        let word = words
            .iter()
            .find(|word| brings_base && names_fetch_head(word))?;
        Some((word.clone(), self.as_fetched()))
    }

    /// The revision git resolves for what `brought` brings where it is the base, with the base as
    /// the command names it.
    fn brought(&self, brought: &Brought) -> Option<(String, String)> {
        let named = |name: &String| (name.clone(), name.clone());
        match brought {
            Brought::Revisions(words) => words.iter().find(|word| self.names(word)).map(named),
            Brought::Upstream => (self.upstream.as_deref())
                .filter(|upstream| self.is_base(upstream))
                .map(|upstream| ("@{upstream}".to_owned(), upstream.to_owned())),
            Brought::Pulled(refspecs) => refspecs.iter().find(|spec| self.pulls(spec)).map(named),
        }
    }

    /// The first revision of `brought` that may bring the base under another name than the base's,
    /// with the base as the command names it: one that git, asked in the worktree `tree`, resolves
    /// to a commit that the base as last fetched holds, such as a commit's id, a tag or
    /// `FETCH_HEAD`; `FETCH_HEAD` or a commit's id whose commit holds the base as last fetched, a
    /// later commit of the base, as a fetch by address gives it; one that resolves to a commit the
    /// local base branch holds, ahead of the base as last fetched, as `-` may name it after a
    /// checkout of that branch; or one the guard cannot read as the
    /// commands before it in the call, `prior`, leave it, or git cannot say whether the base holds,
    /// which so counts as the base, by the base's name, unseen. `FETCH_HEAD` once a fetch of the
    /// same call ran is not resolved here, since that fetch moves it ([`Names::fetch_head`]). A
    /// command that names no revision brings the branch's upstream, where it tracks one. Whether
    /// the branch holds the revision already is the caller's to ask.
    fn resolved(
        &self,
        (git, tree): (&YardGit, &Path),
        brought: &Brought,
        prior: &Prior,
    ) -> Option<Found> {
        let words: Vec<(String, String)> = match brought {
            Brought::Revisions(words) => (words.iter())
                .map(|word| (word.clone(), word.clone()))
                .collect(),
            Brought::Upstream => (self.upstream.iter())
                .map(|upstream| ("@{upstream}".to_owned(), upstream.clone()))
                .collect(),
            Brought::Pulled(_) => return None,
        };
        let (fetched, local) = (self.fetched_reference(), self.local_reference());
        let of_base = |revision: &str| -> Result<bool, YardStoreError> {
            let later = || git.holds_commit(tree, &fetched, revision);
            let ahead = || {
                (local.as_deref())
                    .map_or(Ok(false), |local| git.holds_commit(tree, revision, local))
            };
            Ok(git.holds_commit(tree, revision, &fetched)?
                || (names_commit(revision) && later()?)
                || ahead()?)
        };
        let words = (words.into_iter())
            .filter(|(revision, _)| prior.fetched.is_none() || !names_fetch_head(revision));
        for (revision, named) in words {
            let unseen = if unread(&revision, prior) {
                Unseen::Unread(revision.clone())
            } else {
                match of_base(&revision) {
                    Ok(true) => return Some((revision, named, None)),
                    Ok(false) => continue,
                    Err(error) => Unseen::Unmeasured(error.to_string()),
                }
            };
            return Some((revision, self.as_fetched(), Some(unseen)));
        }
        None
    }

    /// Whether the revision `word` names the base or an ancestor of it.
    fn names(&self, word: &str) -> bool {
        (self.branch_named(word)).is_some_and(|branch| self.is_base(branch))
    }

    /// The branch, short, whose commit or an ancestor of it the revision `word` names: its own, or
    /// the upstream that `<branch>@{upstream}` names, of the branch checked out or of the base;
    /// none for the upstream of any other branch.
    fn branch_named<'w>(&'w self, word: &'w str) -> Option<&'w str> {
        let stem = stem(word);
        let Some(of) = upstream_of(stem) else {
            return Some(short(stem));
        };
        if of.is_empty() || of == "HEAD" || of == self.branch {
            self.upstream.as_deref()
        } else if short(of) == self.base {
            self.fetched.as_deref()
        } else {
            None
        }
    }

    /// Why the move to `revision`, a revision of the base the guard read that the branch does not
    /// hold yet, cannot be measured where the base as last fetched does not hold it, as `holds`
    /// asks git: one git resolved as the base, such as a commit the local base branch holds or a
    /// later commit of the base, or the local base branch named, where the base is read from a
    /// remote-tracking branch. A move is measured against the base as last fetched alone. git's
    /// reason where it cannot say; none for a revision the base as last fetched holds, nor for one
    /// that names the base otherwise than as the local base branch, with no git asked.
    pub(super) fn unfetched<E: std::fmt::Display>(
        &self,
        revision: &str,
        holds: impl Fn(&str) -> Result<bool, E>,
    ) -> Option<Unseen> {
        let local = self.local_reference().is_some() && self.names_local(revision);
        if self.names(revision) && !local {
            return None;
        }
        match holds(&self.fetched_reference()) {
            Ok(true) => None,
            Ok(false) => Some(Unseen::Unfetched(self.as_fetched())),
            Err(error) => Some(Unseen::Unmeasured(error.to_string())),
        }
    }

    /// Whether the revision `word` names the local base branch or an ancestor of it: by its own
    /// name, or as the upstream of the branch checked out where that branch tracks it.
    fn names_local(&self, word: &str) -> bool {
        self.branch_named(word) == Some(self.base)
    }

    /// Whether a pull's refspec `spec` names the base's branch on the repository it pulls from.
    fn pulls(&self, spec: &str) -> bool {
        let source = spec.trim_start_matches('+').split(':').next();
        let source = source.map(|source| source.strip_prefix("refs/heads/").unwrap_or(source));
        source.is_some_and(|source| {
            source == self.base || self.remote_branch.as_deref() == Some(source)
        })
    }
}

/// Whether the guard cannot read before the call runs the revision `word` names, as the commands
/// before it in the call, `prior`, leave it: the shell expands it, through a command's output, a
/// variable or a backquote; or it names a branch checked out before, as `@{-1}` does, once a
/// checkout or a switch of the same call moved it.
fn unread(word: &str, prior: &Prior) -> bool {
    word.contains(['$', '`']) || (prior.switched && word.starts_with("@{-"))
}

/// The revision `word` names without the suffix that names an ancestor of it, `~` or `^`.
fn stem(word: &str) -> &str {
    word.split(['~', '^']).next().unwrap_or(word)
}

/// Whether the revision `word` names `FETCH_HEAD` or an ancestor of it.
fn names_fetch_head(word: &str) -> bool {
    stem(word) == "FETCH_HEAD"
}

/// Whether the revision `word` names a commit by no branch's name, which may name a later commit of
/// the base than the base as last fetched: `FETCH_HEAD`, or a commit's id of at least four hex
/// digits, as git abbreviates one, or an ancestor of either.
fn names_commit(word: &str) -> bool {
    let stem = stem(word);
    stem == "FETCH_HEAD" || (stem.len() >= 4 && stem.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// `name` short: without the start of a local or a remote-tracking branch's full name.
fn short(name: &str) -> &str {
    (["refs/heads/", "refs/remotes/", "heads/", "remotes/"].iter())
        .find_map(|start| name.strip_prefix(start))
        .unwrap_or(name)
}

/// The branch whose upstream `stem` names, as `<branch>@{upstream}` or `<branch>@{u}` names it,
/// empty for the branch checked out.
fn upstream_of(stem: &str) -> Option<&str> {
    let (of, mark) = stem.rsplit_once("@{")?;
    let mark = mark.strip_suffix('}')?;
    (mark.eq_ignore_ascii_case("u") || mark.eq_ignore_ascii_case("upstream")).then_some(of)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use yardlog_store::git::YardGit;

    use super::{Brought, Names, Prior, Unseen, names_commit};

    fn names() -> Names<'static> {
        Names {
            base: "develop",
            branch: "feat/shelf",
            fetched: Some("origin/develop".to_owned()),
            remote_branch: Some("develop".to_owned()),
            upstream: Some("origin/feat/shelf".to_owned()),
        }
    }

    #[test]
    fn the_base_is_named_as_its_local_branch_or_as_fetched_by_any_branch_name_git_gives_it() {
        let names = names();
        for word in [
            "develop",
            "refs/heads/develop",
            "heads/develop",
            "origin/develop",
            "refs/remotes/origin/develop",
            "origin/develop~2",
            "develop^",
            "develop@{u}",
            "develop@{UPSTREAM}~1",
        ] {
            assert!(names.names(word), "{word}");
        }
        // A commit's id, a tag or `FETCH_HEAD` is no branch name: git resolves it to a commit,
        // which brings the base where the base as last fetched holds it.
        for word in ["main", "origin/main", "@{u}", "feat/shelf@{upstream}"] {
            assert!(!names.names(word), "{word}");
        }
    }

    #[test]
    fn a_revision_the_shell_expands_counts_as_the_base_by_its_name_with_no_git_asked() {
        // A git that cannot run: a word the shell expands is never resolved.
        let git = YardGit::from_command(|| Command::new("/nonexistent/git"));
        let prior = Prior::default();
        for word in ["$BASE", "$", "$(git rev-parse origin/develop)", "`git"] {
            let brought = Brought::Revisions(vec![word.to_owned()]);
            let unread = Some(Unseen::Unread(word.to_owned()));
            assert_eq!(
                names().resolved((&git, Path::new("/work/tree")), &brought, &prior),
                Some((word.to_owned(), "origin/develop".to_owned(), unread)),
                "{word}"
            );
        }
        // A word it can read is asked of git, which, failing, cannot say whether the base holds it.
        let read = Brought::Revisions(vec!["a1b2c3".to_owned()]);
        let found = names().resolved((&git, Path::new("/work")), &read, &prior);
        assert!(
            matches!(found, Some((_, _, Some(Unseen::Unmeasured(_))))),
            "{found:?}"
        );
    }

    #[test]
    fn the_branch_checked_out_before_counts_as_the_base_once_a_checkout_of_the_same_call_moved_it()
    {
        let git = YardGit::from_command(|| Command::new("/nonexistent/git"));
        let previous = Brought::Revisions(vec!["@{-1}".to_owned()]);
        let switched = Prior {
            switched: true,
            ..Prior::default()
        };
        let unread = Some(Unseen::Unread("@{-1}".to_owned()));
        assert_eq!(
            names().resolved((&git, Path::new("/work")), &previous, &switched),
            Some(("@{-1}".to_owned(), "origin/develop".to_owned(), unread))
        );
        // With no checkout before it, git resolves it as any other revision.
        let before = Prior::default();
        let found = names().resolved((&git, Path::new("/work")), &previous, &before);
        assert!(
            matches!(found, Some((_, _, Some(Unseen::Unmeasured(_))))),
            "{found:?}"
        );
    }

    #[test]
    fn fetch_head_after_a_fetch_of_the_same_call_is_the_base_where_that_fetch_may_bring_it() {
        let names = names();
        let merged = Brought::Revisions(vec!["FETCH_HEAD".to_owned()]);
        let pulled = |refspecs: &[&str]| {
            Brought::Pulled(refspecs.iter().map(|&spec| spec.to_owned()).collect())
        };
        let base = Some(("FETCH_HEAD".to_owned(), "origin/develop".to_owned()));
        for fetched in [Brought::Upstream, pulled(&["main", "develop"])] {
            assert_eq!(names.fetch_head(&merged, &fetched), base, "{fetched:?}");
        }
        assert_eq!(names.fetch_head(&merged, &pulled(&["feature/lend"])), None);
        let ancestor = Brought::Revisions(vec!["develop".to_owned(), "FETCH_HEAD~1".to_owned()]);
        let found = names.fetch_head(&ancestor, &Brought::Upstream);
        assert_eq!(
            found,
            Some(("FETCH_HEAD~1".to_owned(), "origin/develop".to_owned()))
        );
    }

    #[test]
    fn fetch_head_or_a_commit_s_id_may_name_a_later_commit_of_the_base_and_a_branch_name_does_not()
    {
        for word in [
            "FETCH_HEAD",
            "FETCH_HEAD~1",
            "a1b2",
            "a1b2c3d4e5f6",
            "B2B2b2b2^",
        ] {
            assert!(names_commit(word), "{word}");
        }
        for word in [
            "develop",
            "origin/develop",
            "HEAD",
            "abc",
            "v1.0",
            "cafe-lend",
        ] {
            assert!(!names_commit(word), "{word}");
        }
    }

    #[test]
    fn only_the_local_base_branch_may_bring_a_commit_the_base_as_fetched_lacks() {
        let names = names();
        for word in [
            "develop",
            "refs/heads/develop",
            "heads/develop",
            "develop~2",
        ] {
            assert!(names.names_local(word), "{word}");
        }
        // The base as fetched, and its name as the local base's upstream, hold what they bring.
        for word in [
            "origin/develop",
            "refs/remotes/origin/develop~1",
            "develop@{u}",
            "@{u}",
        ] {
            assert!(!names.names_local(word), "{word}");
        }
        let tracking = Names {
            upstream: Some("develop".to_owned()),
            ..names
        };
        assert!(tracking.names_local("@{upstream}"));
    }

    #[test]
    fn a_pull_from_a_remote_whose_name_holds_a_slash_names_the_base_by_its_branch_there() {
        let names = Names {
            fetched: Some("team/origin/develop".to_owned()),
            ..names()
        };
        assert!(names.names("team/origin/develop"));
        assert!(names.names("refs/remotes/team/origin/develop~1"));
        assert!(names.pulls("develop"));
        assert!(!names.pulls("origin/develop"));
        assert_eq!(
            names.fetched_reference(),
            "refs/remotes/team/origin/develop"
        );
    }

    #[test]
    fn the_upstream_brings_the_base_only_where_the_branch_tracks_it() {
        let tracking = Names {
            upstream: Some("origin/develop".to_owned()),
            ..names()
        };
        assert!(tracking.names("@{u}"));
        assert!(tracking.names("HEAD@{upstream}"));
        assert_eq!(
            tracking.brought(&Brought::Upstream),
            Some(("@{upstream}".to_owned(), "origin/develop".to_owned()))
        );
        assert_eq!(names().brought(&Brought::Upstream), None);
    }

    #[test]
    fn a_pull_brings_the_base_where_a_refspec_names_its_branch() {
        let names = names();
        for spec in ["develop", "+refs/heads/develop:refs/remotes/origin/develop"] {
            assert!(names.pulls(spec), "{spec}");
        }
        assert!(!names.pulls("main"));
        let pulled = Brought::Pulled(vec!["main".to_owned(), "develop".to_owned()]);
        assert_eq!(
            names.brought(&pulled),
            Some(("develop".to_owned(), "develop".to_owned()))
        );
    }
}
