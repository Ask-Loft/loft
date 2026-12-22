//! What a guard reads of a rebase, a merge or a pull of an Assembly's base (the Feature "Follow
//! the base"). A shell call's command brings the base into the Assembly's branch where a revision
//! it names, or the branch's upstream where it names none, is the local base branch or the
//! remote-tracking branch that branch tracks, by its short or its full name, with any suffix that
//! names an ancestor, or the upstream of either; and where the branch does not hold that revision
//! yet. Under any other name, a revision brings the base where git resolves it to a commit the
//! base as last fetched holds and the branch does not, such as a commit's id, a tag, `FETCH_HEAD`
//! or the branch checked out before, `-` or `@{-1}`; and one the guard cannot read, a word the
//! shell expands or `@{-1}` once a checkout of the same call moved it, counts as the base. A pull
//! fetches first, so one that names the base brings it whatever the branch holds, and so does a
//! rebase or a merge after a fetch of the same call, which also counts `FETCH_HEAD` as the base
//! where that fetch may bring it. An answer of the person to a base-move question chose it where
//! they chose a rebase for a commit that holds the revision, which only a revision read before the
//! call runs can show. Only git's configuration and its commits are read: nothing is fetched.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use yardlog::YardLog;
use yardlog::assembly::base_move::rebase_chosen;
use yardlog::guards::{self, Action, Follow, Integration, Rule, Unseen};
use yardlog::log::Root;
use yardlog_store::git::YardGit;

use super::{Judged, Subject, judge, opened, root_at};
use crate::yard::branch::Branch;
use crate::yard::session::consult::{Brings, Brought, Prior};

/// The breach of the first of `brought` that brings an Assembly's base into its branch and breaks
/// a rule, started by `subject`'s agent; and each worktree located on the way, for the call's next
/// judge.
pub(super) fn judged(subject: Subject, brought: &[Brings]) -> (Option<Judged>, Vec<Seen>) {
    let mut seen = Vec::new();
    for brings in brought {
        let at = Seen::take(&mut seen, Path::new(&brings.dir));
        let judged = at
            .follows(brings)
            .and_then(|action| at.judged(subject, action));
        seen.push(at);
        if judged.is_some() {
            return (judged, seen);
        }
    }
    (None, seen)
}

/// A worktree a guard located for a shell call from the directory `dir`: its branch with its Yard
/// Log's root, none where it holds no Yard Log, and its open Yard Log once read. A later judge of
/// the same call that reads that worktree asks git nothing again.
pub(super) struct Seen {
    dir: PathBuf,
    found: Option<(Branch, Root)>,
    log: OnceCell<Option<YardLog>>,
}

impl Seen {
    /// The worktree at `dir`, as [`root_at`] locates it.
    fn at(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
            found: root_at(dir),
            log: OnceCell::new(),
        }
    }

    /// The worktree of `seen` at `dir`, taken out of it, where it holds one: one located from
    /// `dir`, or whose top `dir` is.
    pub(super) fn find(seen: &mut Vec<Self>, dir: &Path) -> Option<Self> {
        let at = seen.iter().position(|each| {
            each.dir == dir || (each.found.as_ref()).is_some_and(|(branch, _)| branch.tree() == dir)
        })?;
        Some(seen.swap_remove(at))
    }

    /// The worktree of `seen` at `dir`, taken out of it, or else located.
    pub(super) fn take(seen: &mut Vec<Self>, dir: &Path) -> Self {
        Self::find(seen, dir).unwrap_or_else(|| Self::at(dir))
    }

    /// Whether the root of its Yard Log holds an Assembly the person paused.
    pub(super) fn paused(&self) -> bool {
        (self.found.as_ref())
            .and_then(|(_, root)| root.assembly.as_ref()?.open_pause())
            .is_some()
    }

    /// The branch's Yard Log, where it is open, read once.
    fn open(&self) -> Option<&YardLog> {
        let (branch, _) = self.found.as_ref()?;
        self.log.get_or_init(|| opened(branch)).as_ref()
    }

    /// The branch's open Yard Log and the top of its worktree.
    pub(super) fn into_open(self) -> Option<(YardLog, PathBuf)> {
        let Self { found, log, .. } = self;
        let (branch, _) = found?;
        let log = log.into_inner().flatten().or_else(|| opened(&branch))?;
        Some((log, branch.tree().to_owned()))
    }

    /// The breach of `action`, started by `subject`'s agent, judged against its open Yard Log.
    fn judged(&self, subject: Subject, action: Action) -> Option<Judged> {
        let (branch, _) = self.found.as_ref()?;
        judge(subject, (self.open()?, branch.tree()), &[action], false).pop()
    }

    /// The action of the Assembly whose branch `brings` brings its base into; none where Yard Log
    /// is plain or closed, the command brings no base, or the Assembly's root shows that no rule
    /// can hold it: not paused, and at a station where it follows its base freely, or at Build
    /// with no task active. Whether the person chose a rebase for it is asked of git only where a
    /// rule reads it.
    fn follows(&self, brings: &Brings) -> Option<Action> {
        let (branch, root) = self.found.as_ref()?;
        let assembly = root.assembly.as_deref()?;
        let paused = assembly.open_pause().is_some();
        let rule = guards::follow_rule(Some(assembly));
        if root.closed.is_some() || !(paused || rule.is_some()) {
            return None;
        }
        let log = self.open()?;
        let active = guards::active_tasks(log);
        if !paused && rule == Some(Rule::FollowBaseMidTask) && active.is_empty() {
            return None;
        }
        let names = Names::read(
            &branch.git,
            branch.tree(),
            (&root.base, branch.store.branch()),
        )?;
        let (revision, base, unseen) = names.found((&branch.git, branch.tree()), brings)?;
        // What a pull's own fetch or an earlier one moves, or what the guard cannot read, the
        // branch's commits say nothing of.
        let seen = unseen.is_none() && brings.by != Integration::Pull;
        let holds = |of: &str| branch.git.holds_commit(branch.tree(), &revision, of);
        if seen && holds("HEAD").ok()? {
            return None;
        }
        let chosen = !paused
            && seen
            && rule == Some(Rule::FollowBaseUnasked)
            && rebase_chosen(log).any(|commit| holds(commit).unwrap_or(false));
        let follow = Follow {
            by: brings.by,
            base,
            chosen,
            active,
            unseen,
        };
        Some(Action::FollowBase(follow))
    }
}

/// A revision a command brings where it is the base, the base as the command names it, and why
/// the guard cannot see before the call runs what that revision names, where it cannot.
type Found = (String, String, Option<Unseen>);

/// The names of an Assembly's base in its worktree.
struct Names<'a> {
    /// The local base branch.
    base: &'a str,
    /// The branch checked out.
    branch: &'a str,
    /// The remote-tracking branch the local base tracks, short, where it tracks a remote's.
    fetched: Option<String>,
    /// The base's branch on that remote, as a pull names it.
    remote_branch: Option<String>,
    /// The upstream of the branch checked out, short, where it tracks one.
    upstream: Option<String>,
}

impl<'a> Names<'a> {
    /// The names of the base `base` of the branch `branch` checked out in the worktree whose top
    /// is `tree`, as git's configuration gives them; none where git cannot tell.
    fn read(git: &YardGit, tree: &Path, (base, branch): (&'a str, &'a str)) -> Option<Self> {
        let tracked = git.tracked_remote(tree, base).ok()?;
        Some(Self {
            base,
            branch,
            fetched: (tracked.as_ref()).map(|(remote, branch)| format!("{remote}/{branch}")),
            remote_branch: tracked.map(|(_, branch)| branch),
            upstream: git.upstream(tree, branch).ok()?,
        })
    }

    /// The base as git last fetched it, by its full reference name.
    fn fetched_reference(&self) -> String {
        match &self.fetched {
            Some(fetched) => format!("refs/remotes/{fetched}"),
            None => format!("refs/heads/{}", self.base),
        }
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
    /// git, asked in the worktree `tree`, resolves it to a commit the base as last fetched holds.
    fn found(&self, resolves: (&YardGit, &Path), brings: &Brings) -> Option<Found> {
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
        let (revision, base) = self.resolved(resolves, &brings.brought, &brings.prior)?;
        let unseen = unread(&revision, &brings.prior).then(|| Unseen::Unread(revision.clone()));
        Some((revision, base, unseen))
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
    /// `FETCH_HEAD`; or one the guard cannot read as the commands before it in the call, `prior`,
    /// leave it, which so counts as the base, by the base's name. `FETCH_HEAD` once a fetch of the
    /// same call ran is not resolved here, since that fetch moves it ([`Names::fetch_head`]). A
    /// command that names no revision brings the branch's upstream, where it tracks one. Whether
    /// the branch holds the revision already is the caller's to ask.
    fn resolved(
        &self,
        (git, tree): (&YardGit, &Path),
        brought: &Brought,
        prior: &Prior,
    ) -> Option<(String, String)> {
        let words: Vec<(String, String)> = match brought {
            Brought::Revisions(words) => (words.iter())
                .map(|word| (word.clone(), word.clone()))
                .collect(),
            Brought::Upstream => (self.upstream.iter())
                .map(|upstream| ("@{upstream}".to_owned(), upstream.clone()))
                .collect(),
            Brought::Pulled(_) => return None,
        };
        let fetched = self.fetched_reference();
        let (revision, named) = (words.into_iter())
            .filter(|(revision, _)| prior.fetched.is_none() || !names_fetch_head(revision))
            .find(|(revision, _)| {
                unread(revision, prior)
                    || git.holds_commit(tree, revision, &fetched).unwrap_or(false)
            })?;
        let base = if unread(&revision, prior) {
            self.as_fetched()
        } else {
            named
        };
        Some((revision, base))
    }

    /// Whether the revision `word` names the base or an ancestor of it.
    fn names(&self, word: &str) -> bool {
        let stem = word.split(['~', '^']).next().unwrap_or(word);
        let Some(of) = upstream_of(stem) else {
            return self.is_base(short(stem));
        };
        let upstream = if of.is_empty() || of == "HEAD" || of == self.branch {
            self.upstream.as_deref()
        } else if short(of) == self.base {
            self.fetched.as_deref()
        } else {
            None
        };
        upstream.is_some_and(|upstream| self.is_base(upstream))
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

/// Whether the revision `word` names `FETCH_HEAD` or an ancestor of it.
fn names_fetch_head(word: &str) -> bool {
    word.split(['~', '^']).next() == Some("FETCH_HEAD")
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

    use super::{Brought, Names, Prior};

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
            assert_eq!(
                names().resolved((&git, Path::new("/work/tree")), &brought, &prior),
                Some((word.to_owned(), "origin/develop".to_owned())),
                "{word}"
            );
        }
        let read = Brought::Revisions(vec!["a1b2c3".to_owned()]);
        assert_eq!(
            names().resolved((&git, Path::new("/work")), &read, &prior),
            None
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
        assert_eq!(
            names().resolved((&git, Path::new("/work")), &previous, &switched),
            Some(("@{-1}".to_owned(), "origin/develop".to_owned()))
        );
        // With no checkout before it, git resolves it as any other revision.
        let before = Prior::default();
        assert_eq!(
            names().resolved((&git, Path::new("/work")), &previous, &before),
            None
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
