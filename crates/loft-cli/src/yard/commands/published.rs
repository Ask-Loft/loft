//! `loft yard published` (the Record a publish after the merge Feature): on the base branch, once
//! `loft publish` is committed, records the `publish` view of the tree in the Yard Log of the
//! branch the merge brought in, in its last stage, after its close. It is refused on another
//! branch, for Yard Log the base branch does not hold, and for Yard Log that holds such a publish
//! already; a refusal changes no file.
//!
//! The base branch is the one Yard Log's root records, or the local branch that stands for it:
//! the one that tracks it, or, where the branch run on tracks none, the one it names on a remote,
//! as `origin/develop` names `develop`. Where the tree holds the base branch's own Yard Log too,
//! the base branch that one records is taken as well, along the stack of branches.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::input::LoftRequest;
use yardlog::record::body::{Loft, View};
use yardlog::write::published::Unpublished;
use yardlog_store::git::YardGit;
use yardlog_store::{Held, Place, YardStore, YardStoreError};

use crate::finish::Finished;
use crate::yard::args::PublishedArgs;
use crate::yard::branch::{Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::page::views::Views;
use crate::yard::working_tree::{Follows, target};

const SCHEMA: &str = "loft-yard-published/1";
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
    let Some(base) = recorded_base(&branch.store, &held)? else {
        return Err(refused(&branch, &held, absent()));
    };
    if on != base {
        let run_on = RunOn {
            git: &branch.git,
            dir: &dir,
            upstream: branch.git.upstream(&dir, &on)?,
            branch: &on,
        };
        let (reached, followed) = run_on.along_the_stack(&place, &named, base.clone())?;
        if !reached {
            let error = run_on.not_base(&named, &followed);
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
    let applied = branch.update(|current| {
        let mut log = current.ok_or_else(|| Unapplied::Refused(absent()))?;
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

/// The base branch that the Yard Log `store` holds records, as it is `held`; none where the tree
/// holds none of it.
fn recorded_base(store: &YardStore, held: &Held) -> Result<Option<String>, Failure> {
    Ok(match held {
        Held::Log(log) => Some(log.root.base.clone()),
        Held::Newer(_) => store.read_partial()?.map(|partial| partial.log.root.base),
        Held::Absent => None,
    })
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
    /// it tracks `base`; or, tracking none, `base` names it on a remote that git's configuration
    /// names, as `origin/develop` names `develop`.
    fn stands_for(&self, base: &str) -> Result<bool, Failure> {
        if base == self.branch {
            return Ok(true);
        }
        if let Some(upstream) = &self.upstream {
            return Ok(base == upstream);
        }
        let remote = base
            .strip_suffix(self.branch)
            .and_then(|rest| rest.strip_suffix('/'));
        match remote {
            Some(remote) if !remote.is_empty() => Ok(self.git.is_remote(self.dir, remote)?),
            _ => Ok(false),
        }
    }

    /// The base branches followed from `base`, the one the Yard Log of `named` records, along
    /// the stack, and whether the branch stands for the last of them: each next one is the base
    /// branch that the tree's Yard Log of the one before records. The stack ends where the tree
    /// holds no Yard Log of a base branch, and where one leads back to a Yard Log followed.
    fn along_the_stack(
        &self,
        place: &Place,
        named: &str,
        base: String,
    ) -> Result<(bool, Vec<String>), Failure> {
        let mut followed = vec![base];
        loop {
            let last = followed.last().map_or("", String::as_str);
            if self.stands_for(last)? {
                return Ok((true, followed));
            }
            let next = match YardStore::new(place.on(last)) {
                Ok(store) => recorded_base(&store, &store.read()?)?,
                // A base branch that names no folder of Yard Log has no Yard Log in the tree.
                Err(YardStoreError::Branch(_)) => None,
                Err(error) => return Err(error.into()),
            };
            match next {
                Some(next) if next != named && !followed.contains(&next) => followed.push(next),
                _ => return Ok((false, followed)),
            }
        }
    }

    /// The error of a publish refused since the branch stands for none of the base branches
    /// `followed` from the one the Yard Log of `named` records.
    fn not_base(&self, named: &str, followed: &[String]) -> Value {
        let on = self.branch;
        let tracks = (self.upstream.as_ref())
            .map(|upstream| format!(", which tracks {upstream}"))
            .unwrap_or_default();
        let (recorded, along) = followed
            .split_first()
            .map_or(("", &[][..]), |(first, rest)| (first.as_str(), rest));
        let along = if along.is_empty() {
            String::new()
        } else {
            format!(", followed along the stack to {}", along.join(", then "))
        };
        let message = format!(
            "a publish is recorded on the base branch only: this ran on {on}{tracks}, while the Yard Log of {named} records the base branch {recorded}{along}; run it on a base branch or on a branch that tracks one"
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
