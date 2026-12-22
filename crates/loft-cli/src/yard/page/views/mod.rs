//! The `loft` views a `loft` block records (the Record a Loft view Feature), computed by this
//! `loft`'s own library over the tree that holds Yard Log, never by another `loft`. Each report
//! holds the document the matching command prints, as it prints it, under the command's name:
//! `status` for a `spec-change` or a `publish` view, `check` for `findings`, `reconcile` for
//! `trace`; a `decision` view holds the decision as the tree holds it. A report is recorded
//! whole, with the number of items of each of its lists (`counts`). A `spec-change` view holds
//! beside them the change's diagram and diff, `graph`, and what it reaches, `impact`.

mod counts;
mod decision;
mod graph;
mod graph_copies;
pub mod moved;
pub mod part;
mod trace;
mod words;

use std::collections::BTreeSet;
use std::path::Path;

use loftspec::change::publish::{ReadTree, RepoState};
use loftspec::identity::Key;
use loftspec::model::document::Document;
use loftspec_store::repository::{GitCommand, MergeBase, Repository as _};
use serde_json::{Value, json};
use yardlog::Time;
use yardlog::input::LoftRequest;
use yardlog::record::body::{Recorded, View};
use yardlog::record::datum::Datum;

use crate::machine::version;
use crate::stop::Stop;
use crate::tree::opened::Opened;
use crate::tree::{base, check, status};

/// Each node and decision whose key is one of `keys` that the specification under `tree` holds,
/// with its key, its label and its name, in the order of their keys; none where the tree holds no
/// specification that reads.
pub fn named(tree: &Path, keys: &BTreeSet<Key>) -> Option<Value> {
    let Value::Object(named) = in_document(tree, |document| graph::named(document, keys))? else {
        return None;
    };
    let nodes = named.into_iter().map(|(key, mut node)| {
        node["key"] = Value::String(key);
        node
    });
    Some(Value::Array(nodes.collect()))
}

/// The keys of `keys` that name a node or a decision of the specification the branch under `tree`
/// left at `base`; none where that revision holds no specification that reads.
pub fn held_at(tree: &Path, base: &str, keys: &BTreeSet<Key>) -> BTreeSet<Key> {
    let Ok(based) = base::read_tree(&GitCommand::default(), tree, base) else {
        return BTreeSet::new();
    };
    let named = graph::named(&based.document, keys);
    (keys.iter().copied())
        .filter(|key| named.get(key.to_string()).is_some())
        .collect()
}

/// Each node and decision whose key is one of `keys` that the specification under `tree` holds,
/// with each node above one of them and the criteria of each Requirement among them, as the page
/// places them; none where the tree holds no specification that reads.
pub fn around(tree: &Path, keys: &BTreeSet<Key>) -> Option<Value> {
    in_document(tree, |document| graph::around(document, keys)).map(Value::Array)
}

/// What `read` gives of the specification under `tree`; none where the tree holds none that
/// reads.
fn in_document<T>(tree: &Path, read: impl FnOnce(&Document) -> T) -> Option<T> {
    let opened = Opened::open(tree).ok()?;
    let held = ReadTree::read(&opened.files).ok()?;
    Some(read(held.document()))
}

/// Computes the `loft` views of a batch over the tree under `tree`, the directory the command
/// runs in, whose `spec/` the matching commands run there read; at `at`, comparing with `base`
/// where a view names no base revision. A `trace` view covers, beside the branch's criteria, the
/// criteria `covered` names: a main Assembly's whole approved spec diff's (the Feature "Ship a
/// split feature").
pub struct Views<'a> {
    pub tree: &'a Path,
    pub base: &'a str,
    pub at: Time,
    pub covered: &'a BTreeSet<Key>,
}

impl Views<'_> {
    /// The report of the view a block asks for, and where and when it was computed.
    ///
    /// # Errors
    ///
    /// The tree holds no specification that reads, or the view cannot be computed; the error
    /// says why.
    pub fn report(&self, request: &LoftRequest) -> Result<(Recorded, Datum), String> {
        let reported = self.reported(request);
        let (recorded, mut report) = reported.map_err(|stop| stop.lines.join("; "))?;
        counts::count(&mut report, request.view);
        Ok((recorded, Datum::from(&report)))
    }

    /// Where and when the report is computed, and the report of the view `request` asks for:
    /// the repository's state is asked for once, and the tree is read once, for both.
    fn reported(&self, request: &LoftRequest) -> Result<(Recorded, Value), Stop> {
        let git = GitCommand::default();
        let state = git.state(self.tree)?;
        let mut recorded = self.recorded(&git, &state);
        let opened = Opened::open(self.tree)?;
        let base = request.base.as_deref().unwrap_or(self.base);
        let report = match request.view {
            View::SpecChange => {
                let tree = ReadTree::read(&opened.files)?;
                // A tree whose references do not resolve has no state root; its view records none.
                recorded.state_root = tree.roots().ok().map(|(_, state)| state.to_string());
                let based = base::read_tree(&git, self.tree, base)?;
                let mut status = status::Report::of(&opened.store, &tree, || Ok(state))?;
                status.compare(&based, &tree);
                let linked = loftspec::inspect::trace::read(opened.store.trace()?.as_deref())?;
                json!({
                    "status": status.document(),
                    "graph": graph::report(&based.document, tree.document()),
                    "impact": graph::impact(&based.document, tree.document(), &linked),
                })
            }
            View::Publish => self.publish(&git, &opened, state)?,
            View::Findings => {
                let based = base::read(&git, self.tree, base)?;
                let baseline = check::Baseline {
                    revision: base,
                    commit: &based.commit,
                    files: &based.files,
                };
                let check = check::Report::of(&opened.files, Some(baseline))?;
                let (document, _) = loftspec::codec::read_sited(&opened.files)?;
                let nodes = graph::named(&document, &check.subjects());
                json!({ "check": check.document(check.outcome(None)), "nodes": nodes })
            }
            View::Trace => trace::report(&trace::Over {
                git: &git,
                root: self.tree,
                opened: &opened,
                state,
                base,
                covered: self.covered,
            })?,
            View::Decision => {
                let named = request.decision.as_deref().ok_or_else(|| {
                    Stop::one("view", "a `decision` view names its decision".to_owned())
                })?;
                decision::report(&opened.files, named)?
            }
        };
        Ok((recorded, report))
    }

    /// The lock and whether the tree matches it, compared with the commit that last wrote the
    /// lock where one did, and the nodes and decisions that carry a label, counted by kind.
    fn publish(&self, git: &GitCommand, opened: &Opened, state: RepoState) -> Result<Value, Stop> {
        // git has just told the repository's state, so a `git log` that fails here is one on a
        // branch with no commit yet, which no commit of the lock precedes: the view then compares
        // with nothing, as for a lock no commit wrote.
        let written = git.lock_written(self.tree).ok().flatten();
        let tree = ReadTree::read(&opened.files)?;
        let mut status = status::Report::of(&opened.store, &tree, || Ok(state))?;
        if let Some(written) = written {
            status.compare(&base::read_tree(git, self.tree, &written)?, &tree);
        }
        Ok(json!({ "status": status.document(), "labels": graph::labels(tree.document()) }))
    }

    /// Where and when the report is computed: the commit, the branch, whether `spec/` held
    /// changes not committed, as `state` gives them, and this `loft`'s version.
    fn recorded(&self, git: &GitCommand, state: &RepoState) -> Recorded {
        // `git merge-base HEAD HEAD` names HEAD's commit; a branch with no commit has none.
        let commit = match git.merge_base(self.tree, "HEAD") {
            Ok(MergeBase::Commit(commit)) => Some(commit),
            Ok(MergeBase::Unrelated) | Err(_) => None,
        };
        Recorded {
            commit,
            branch: state.branch.clone(),
            dirty: !state.modified.is_empty(),
            state_root: None,
            loft: version::VERSION.to_owned(),
            at: self.at,
        }
    }
}
