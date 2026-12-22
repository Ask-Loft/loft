//! What a guard reads of a rebase, a merge or a pull of an Assembly's base (the Feature "Follow
//! the base"). A shell call's command brings the base into the Assembly's branch where a revision
//! it names, or the branch's upstream where it names none, is the local base branch or the
//! remote-tracking branch that branch tracks, by its short or its full name, with any suffix that
//! names an ancestor, or the upstream of either; and where the branch does not hold that revision
//! yet. A pull fetches first, so one that names the base brings it whatever the branch holds. An
//! answer of the person to a base-move question chose it where they chose a rebase for a commit
//! that holds the revision. For an action that changes `spec/` of an Assembly past Specify, a
//! guard reads the paths git holds as unmerged while a rebase or a merge is stopped in the tree.
//! Only git's configuration and its commits are read: nothing is fetched.

use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use yardlog::assembly::base_move::rebase_chosen;
use yardlog::guards::{self, Action, Follow, Integration, Place};
use yardlog::{Agent, YardLog};
use yardlog_store::git::YardGit;

use super::{Judged, Subject, judge, open_log, root_at};
use crate::yard::session::consult::{Brings, Brought};

/// The breach of the first of `brought` that brings an Assembly's base into its branch and breaks
/// a rule, started by `subject`'s agent.
pub(super) fn judged(subject: Subject, brought: &[Brings]) -> Option<Judged> {
    brought.iter().find_map(|brings| {
        let (log, tree, action) = follows(subject.agent, brings)?;
        judge(subject, (&log, &tree), &[action], false).pop()
    })
}

/// The open Yard Log of the Assembly whose branch `brings` brings its base into, the top of its
/// worktree, and the action; none where Yard Log is plain, or the command brings no base.
fn follows(agent: &Agent, brings: &Brings) -> Option<(YardLog, PathBuf, Action)> {
    let dir = Path::new(&brings.dir);
    let (branch, root) = root_at(dir)?;
    root.assembly.as_ref()?;
    let names = Names::read(
        &branch.git,
        branch.tree(),
        (&root.base, branch.store.branch()),
    )?;
    let (revision, base) = names.brought(&brings.brought)?;
    let (log, tree) = open_log(None, agent, dir)?;
    let fetches = brings.by == Integration::Pull;
    let holds = |of: &str| branch.git.holds_commit(&tree, &revision, of);
    if !fetches && holds("HEAD").ok()? {
        return None;
    }
    let chosen = !fetches && rebase_chosen(&log).any(|commit| holds(commit).unwrap_or(false));
    let follow = Follow {
        by: brings.by,
        base,
        chosen,
        active: guards::active_tasks(&log),
    };
    Some((log, tree, Action::FollowBase(follow)))
}

/// The paths git holds as unmerged in the worktree whose top is `root`, where a rebase or a merge
/// is stopped there and one of `actions` changes `spec/` of the Assembly Yard Log `log` holds,
/// past Specify: the stop lifts the Assembly's rule from an edit of those paths, and every rule
/// over a commit of `spec/` from a commit, which continues it. None otherwise.
pub(super) fn stopped(log: &YardLog, root: &Path, actions: &[Action]) -> Option<Vec<String>> {
    guards::past_specify(log.assembly())?;
    let changes_spec = actions.iter().any(|action| match action {
        Action::Edit(files) | Action::Commit { files, .. } => {
            files.iter().any(|file| file.place() == Place::Spec)
        }
        _ => false,
    });
    if !changes_spec {
        return None;
    }
    GitCommand::default().stopped_unmerged(root).ok().flatten()
}

/// Whether a rebase or a merge is stopped in the worktree whose top is `root`, of the Assembly Yard
/// Log `log` holds, past Specify. There the guards let through no edit under `spec/` but of a file
/// git holds as unmerged, so that an agent whose events leave it in `spec` is in it by resolving
/// the stop alone, which holds none of its other edits and keeps none of its turns going.
pub(super) fn resolving(log: &YardLog, root: &Path) -> bool {
    guards::past_specify(log.assembly()).is_some()
        && matches!(GitCommand::default().stopped_unmerged(root), Ok(Some(_)))
}

/// The names of an Assembly's base in its worktree.
struct Names<'a> {
    /// The local base branch.
    base: &'a str,
    /// The branch checked out.
    branch: &'a str,
    /// The remote-tracking branch the local base tracks, short, where it tracks a remote's.
    fetched: Option<String>,
    /// The upstream of the branch checked out, short, where it tracks one.
    upstream: Option<String>,
}

impl<'a> Names<'a> {
    /// The names of the base `base` of the branch `branch` checked out in the worktree whose top
    /// is `tree`, as git's configuration gives them; none where git cannot tell.
    fn read(git: &YardGit, tree: &Path, (base, branch): (&'a str, &'a str)) -> Option<Self> {
        let fetched = git.fetched_base(tree, base).ok()?;
        Some(Self {
            base,
            branch,
            fetched: fetched.strip_prefix("refs/remotes/").map(str::to_owned),
            upstream: git.upstream(tree, branch).ok()?,
        })
    }

    /// Whether the branch named `short` is the base, local or as fetched.
    fn is_base(&self, short: &str) -> bool {
        short == self.base || self.fetched.as_deref() == Some(short)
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
        let remote = (self.fetched.as_deref()).and_then(|fetched| fetched.split_once('/'));
        source.is_some_and(|source| {
            source == self.base || remote.is_some_and(|(_, branch)| branch == source)
        })
    }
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
    use super::{Brought, Names};

    fn names() -> Names<'static> {
        Names {
            base: "develop",
            branch: "feat/shelf",
            fetched: Some("origin/develop".to_owned()),
            upstream: Some("origin/feat/shelf".to_owned()),
        }
    }

    #[test]
    fn the_base_is_named_as_its_local_branch_or_as_fetched_by_any_name_git_gives_it() {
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
        for word in [
            "main",
            "origin/main",
            "@{u}",
            "feat/shelf@{upstream}",
            "a1b2c3",
        ] {
            assert!(!names.names(word), "{word}");
        }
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
