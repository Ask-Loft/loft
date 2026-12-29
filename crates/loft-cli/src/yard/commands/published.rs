//! `loft yard published` (the Record a publish after the merge Feature): on the base branch, once
//! `loft publish` is committed, records the `publish` view of the tree in the Yard Log of the
//! branch the merge brought in, in its last stage, after its close. It is refused on another
//! branch, for Yard Log the base branch does not hold, and for Yard Log that holds such a publish
//! already; a refusal changes no file.
//!
//! The base branch is the one Yard Log's root records, or the local branch that stands for it:
//! the one it names on a remote that git's configuration names, as `origin/develop` names
//! `develop`, where that branch tracks it or none. Where the tree holds the base branch's own Yard
//! Log too, or that of the branch it names on a remote, under that branch's name or moved to its
//! new name since a rename, the base branch that one records is taken as well, along the stack of
//! branches.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::Actor;
use yardlog::input::LoftRequest;
use yardlog::record::body::{Loft, View};
use yardlog::write::published::Unpublished;
use yardlog_store::git::YardGit;
use yardlog_store::{Held, Place, YardStore, session};

use crate::finish::Finished;
use crate::yard::args::PublishedArgs;
use crate::yard::branch::{Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::page::views::Views;
use crate::yard::working_tree::{Follows, target};

pub const SCHEMA: &str = "loft-yard-published/1";
const OUTCOME: &str = "recorded";

pub fn run(root: &Path, args: PublishedArgs) -> Finished {
    let as_json = args.output.json();
    let recorded = attempt(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, recorded, |_, fields| {
        format!(
            "Recorded the publish in the Yard Log of {} at revision {}",
            fields["branch"].as_str().unwrap_or_default(),
            fields["revision"]
        )
    })
}

fn attempt(dir: &Path, args: PublishedArgs) -> Result<Value, Failure> {
    let named_tree = args.writer.tree.clone();
    let caller = Caller::new(&args.writer.into());
    let git = YardGit::default();
    // A publish is recorded from the base branch's worktree: it never follows the agent's work.
    let dir = target(
        dir,
        named_tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Directory,
    )?;
    let place = Place::locate(&git, &dir)?;
    let at = crate::yard::now()?;
    let on = place.branch()?.to_owned();
    let named = args.branch;
    let branch = Branch::at(git, place.on(&named), args.beyond)?;
    let held = branch.store.read()?;
    let absent = || {
        let message = format!(
            "the base branch holds no such Yard Log: this ran on {on}, whose tree holds no Yard Log of {named}"
        );
        failure::error("absent", &message)
    };
    // The base branch is the one the named Yard Log records; a tree that holds none of it has
    // none to name.
    let base = match &held {
        Held::Log(log) => Some(log.root.base.clone()),
        Held::Newer(_) => root_base(&branch.store)?,
        Held::Absent => None,
    };
    let Some(base) = base else {
        return Err(refused(&branch, &held, absent()));
    };
    if on != base {
        let run_on = RunOn {
            git: &branch.git,
            dir: &dir,
            upstream: branch.git.upstream(&dir, &on)?,
            branch: &on,
        };
        if let Some(error) = run_on.refusal(&place, &named, &base)? {
            return Err(refused(&branch, &Held::Absent, error));
        }
    }
    let views = Views {
        tree: &dir,
        base: &base,
        at,
    };
    let loft = publish_view(&views, args.note).map_err(|error| refused(&branch, &held, error))?;
    let agent = caller.agent().clone();
    // The merge that brought an Assembly's Yard Log into this tree, where no one recorded it, is
    // recorded first, as git gives it, in the same write: a refused publish records neither.
    let sighting = match &held {
        Held::Log(log) => branch.sighting_from_base(log)?,
        Held::Newer(_) | Held::Absent => None,
    };
    let applied = branch.update(|current| {
        let mut log = current.ok_or_else(|| Unapplied::Refused(absent()))?;
        if let Some(sighting) = sighting {
            sighting.record(&mut log, Actor::Agent(agent.clone()), at);
        }
        let recorded = yardlog::write::published::record(&mut log, loft, agent, at)
            .map_err(|refused| Unapplied::Refused(unpublished(&refused)))?;
        Ok((log, recorded))
    })?;
    match applied {
        Ok((id, key, revision)) => {
            let mut fields = branch.fields(revision);
            fields["block"] = json!({ "id": id.as_str(), "key": key.to_string() });
            Ok(fields)
        }
        Err(error) => Err(refused(&branch, &branch.store.read()?, error)),
    }
}

/// The base branch that the root of the Yard Log `store` holds records, read without its stages
/// where this `loft` reads the root's format; none where the tree holds none of it.
fn root_base(store: &YardStore) -> Result<Option<String>, Failure> {
    Ok(match store.read_root()? {
        Some(Ok(root)) => Some(root.base),
        Some(Err(_)) => store.read_partial()?.map(|partial| partial.log.root.base),
        None => None,
    })
}

/// The remote on which `base` names `branch`, as `origin/develop` names `develop` on `origin`;
/// none where `base` is not `branch` on some remote.
fn remote_of<'a>(base: &'a str, branch: &str) -> Option<&'a str> {
    base.strip_suffix(branch)
        .and_then(|rest| rest.strip_suffix('/'))
        .filter(|remote| !remote.is_empty())
}

/// The branch a publish runs on, and the branch it tracks as its upstream.
struct RunOn<'a> {
    git: &'a YardGit,
    dir: &'a Path,
    branch: &'a str,
    upstream: Option<String>,
}

impl RunOn<'_> {
    /// Whether the branch stands for `base`, a base branch a Yard Log records: it is `base`, or
    /// `base` names it on a remote that git's configuration names, as `origin/develop` names
    /// `develop`, and the branch tracks `base` or none. A branch of another name never stands for
    /// `base`, though it tracks it, as git sets a branch created from `origin/develop` to.
    fn stands_for(&self, base: &str) -> Result<bool, Failure> {
        let tracked = self
            .upstream
            .as_deref()
            .is_none_or(|upstream| upstream == base);
        Ok(base == self.branch || (tracked && self.on_remote(base, self.branch)?))
    }

    /// Whether `base` names `branch` on a remote that git's configuration names, as
    /// `origin/develop` names `develop`.
    fn on_remote(&self, base: &str, branch: &str) -> Result<bool, Failure> {
        Ok(match remote_of(base, branch) {
            Some(remote) => self.git.is_remote(self.dir, remote)?,
            None => false,
        })
    }

    /// The branch, of the `logs` whose Yard Log the tree holds, that the base branch `base`
    /// leads to: `base` itself, or the branch `base` names on a remote that git's configuration
    /// names, as `origin/feat/parent` names `feat/parent`.
    fn log_of<'a>(&self, logs: &'a [String], base: &str) -> Result<Option<&'a str>, Failure> {
        if let Some(log) = logs.iter().find(|log| *log == base) {
            return Ok(Some(log));
        }
        for log in logs {
            if self.on_remote(base, log)? {
                return Ok(Some(log));
            }
        }
        Ok(None)
    }

    /// The branch, of the `logs` whose Yard Log the tree holds, whose Yard Log was moved there
    /// when the branch that the base branch `base` leads to was renamed.
    fn renamed<'a>(
        &self,
        place: &Place,
        logs: &'a [String],
        base: &str,
    ) -> Result<Option<&'a str>, Failure> {
        for log in logs {
            if self.moved_from(place, log, base)? {
                return Ok(Some(log));
            }
        }
        Ok(None)
    }

    /// Whether the Yard Log of `log` was moved there from the branch that the base branch `base`
    /// leads to: its root records that branch's name as the name it was opened with, or as its
    /// branch until a write records the new one. A Yard Log whose root does not read was not.
    fn moved_from(&self, place: &Place, log: &str, base: &str) -> Result<bool, Failure> {
        let read = YardStore::new(place.on(log)).and_then(|store| store.read_root());
        let Ok(Some(Ok(root))) = read else {
            return Ok(false);
        };
        for name in root.opened_as.iter().chain([&root.branch]) {
            if name != log && (name == base || self.on_remote(base, name)?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The error of a publish refused since the branch stands for none of the base branches
    /// followed along the stack from `base`, the one the Yard Log of `named` records; none where
    /// it stands for one of them. Each next one is the base branch that the tree's Yard Log of
    /// the one before records. The stack ends where the tree holds no Yard Log of a base branch,
    /// and where one leads back to a Yard Log followed, by whichever name.
    fn refusal(&self, place: &Place, named: &str, base: &str) -> Result<Option<Value>, Failure> {
        if self.stands_for(base)? {
            return Ok(None);
        }
        let logs = session::branches(&place.tree)?;
        // The Yard Logs whose base branch the search has read, that of `named` first.
        let mut read = vec![named];
        let mut along = Vec::new();
        let mut log = match self.log_of(&logs, base)? {
            None => self.renamed(place, &logs, base)?,
            found => found,
        }
        .filter(|log| *log != named);
        while let Some(unread) = log {
            read.push(unread);
            let Some(next) = root_base(&YardStore::new(place.on(unread))?)? else {
                break;
            };
            log = self.log_of(&logs, &next)?;
            if log.is_some_and(|log| read.contains(&log)) {
                break;
            }
            if self.stands_for(&next)? {
                return Ok(None);
            }
            // Asked only where the walk would end otherwise: the search reads every root.
            if log.is_none() {
                log = self
                    .renamed(place, &logs, &next)?
                    .filter(|log| !read.contains(log));
            }
            along.push(next);
        }
        Ok(Some(self.not_base(named, base, &along)))
    }

    /// The error of a publish refused since the branch stands for neither `recorded`, the base
    /// branch the Yard Log of `named` records, nor any base branch `along` the stack from it.
    fn not_base(&self, named: &str, recorded: &str, along: &[String]) -> Value {
        let on = self.branch;
        let tracks = self
            .upstream
            .as_ref()
            .map(|upstream| format!(", which tracks {upstream}"))
            .unwrap_or_default();
        let along = if along.is_empty() {
            String::new()
        } else {
            format!(", followed along the stack to {}", along.join(", then "))
        };
        let message = format!(
            "a publish is recorded on the base branch only: this ran on {on}{tracks}, while the Yard Log of {named} records the base branch {recorded}{along}; run it on one of those base branches, or on the local branch whose name one of them gives on a remote that git knows and that tracks it or no branch"
        );
        failure::error("not-base", &message)
    }
}

/// The `publish` view of the tree as the block records it, with the agent's note; or, where it
/// cannot be computed, the error that says why.
fn publish_view(views: &Views<'_>, note: Option<String>) -> Result<Loft, Value> {
    let request = LoftRequest {
        view: View::Publish,
        note: note.clone(),
        base: None,
        decision: None,
        reasons: Vec::new(),
    };
    let (recorded, report) = views.report(&request).map_err(|error| {
        let message = format!("the `publish` view could not be computed: {error}");
        failure::error("view", &message)
    })?;
    Ok(Loft {
        view: View::Publish,
        note,
        base: None,
        decision: None,
        reasons: Vec::new(),
        recorded,
        report,
    })
}

/// The error a refused record reports.
fn unpublished(refused: &Unpublished) -> Value {
    let kind = match refused {
        Unpublished::Recorded(_) => "recorded",
        Unpublished::NoStage => "no-stage",
        Unpublished::NotPublish => "view",
    };
    failure::error(kind, &refused.to_string())
}

fn refused(branch: &Branch, held: &Held, error: Value) -> Failure {
    branch.refused(held, vec![error])
}
