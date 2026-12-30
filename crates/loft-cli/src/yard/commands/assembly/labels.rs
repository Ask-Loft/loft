//! The labels `loft publish` gives shipped Assemblies (the Feature "Label a shipped Assembly"),
//! in a second journaled save after the specification's own: through `yardlog-store`, since the
//! journal of `spec/` writes nothing outside it. Before the specification is saved, the publish
//! learns which Assemblies the branch holds without a label and numbers them, so that a labels
//! file that does not read refuses it while nothing is written; once saved, it binds each node of
//! their approved spec diffs to the label it then holds and writes their labels files. The step
//! runs at every publish on the branch, so a publish run again after one stopped between the two
//! saves completes it.

use std::path::Path;

use loftspec::model::bindings::Bindings;
use yardlog::assembly::figures::merged_at;
use yardlog::assembly::labels::{AssemblyLabel, Bound, Labels, Unlabeled, allocate};
use yardlog::codec::labels::LABELS;
use yardlog::record::keys::Key;
use yardlog::{Time, YardLog};
use yardlog_store::git::{RootFile, YardGit};
use yardlog_store::session::branches;
use yardlog_store::{Held, Place, YARD, YardStore, YardStoreError};

use crate::yard::page::render_spec_diff::approved_nodes;

/// An Assembly the publish is to label: its store, its Yard Log and its label.
struct Labeling {
    store: YardStore,
    log: YardLog,
    label: AssemblyLabel,
}

/// The Assemblies a publish labels, numbered before anything is written.
pub struct Plan(Vec<Labeling>);

/// An Assembly a publish labeled: its key, its name, its label and its labels file's path from
/// the top of the worktree.
pub struct Labeled {
    pub key: String,
    pub name: String,
    pub label: String,
    pub path: String,
}

/// What the publish of the tree whose top is `root` is to label: each shipped Assembly, neither
/// dropped nor labeled, whose Yard Log the branch's commits hold under `.yard/`, numbered after
/// the highest label any labels file in the tree holds, in the order of their merges. One whose
/// Yard Log another branch brought is shipped only once its own branch was merged.
/// None where the tree holds no `.yard/` or no such Assembly; then no git command runs.
///
/// # Errors
///
/// A Yard Log's root or labels file does not read, or git fails; the message says which.
pub fn plan(root: &Path) -> Result<Option<Plan>, String> {
    if !root.join(YARD).is_dir() {
        return Ok(None);
    }
    learn(root).map_err(|error| error.to_string())
}

fn learn(root: &Path) -> Result<Option<Plan>, YardStoreError> {
    let git = YardGit::default();
    let place = Place::locate(&git, root)?;
    let mut held = Vec::new();
    let mut unlabeled = Vec::new();
    for branch in branches(&place.tree)? {
        let store = YardStore::new(place.on(&branch))?;
        if let Some(labels) = store.labels()? {
            held.push(labels.label);
            continue;
        }
        // The branch's own Yard Log is the work at hand, not one it shipped.
        if place.branch.as_deref() == Some(branch.as_str()) {
            continue;
        }
        let Held::Log(log) = store.read()? else {
            continue;
        };
        let Some(assembly) = log.assembly() else {
            continue;
        };
        let file = store.root_file(log.root.key);
        if assembly.dropped.is_some() || !git.holds(&place.tree, "HEAD", &file)? {
            continue;
        }
        let merged = match merged_at(assembly) {
            None => own_merge(&git, &place.tree, &branch, &log.root.base, &file)?,
            recorded => recorded,
        };
        let Some(merged) = merged else {
            continue;
        };
        let key = log.root.key;
        unlabeled.push((Unlabeled { key, merged }, store, *log));
    }
    if unlabeled.is_empty() {
        return Ok(None);
    }
    let order: Vec<Unlabeled> = unlabeled.iter().map(|(each, ..)| *each).collect();
    let mut labeling = Vec::new();
    for (key, label) in allocate(held, order) {
        if let Some(at) = unlabeled.iter().position(|(each, ..)| each.key == key) {
            let (_, store, log) = unlabeled.swap_remove(at);
            labeling.push(Labeling { store, log, label });
        }
    }
    Ok(Some(Plan(labeling)))
}

/// When `branch`, whose Yard Log has the root `root`, which the commits of the branch checked out
/// in `tree` hold, was merged into that branch, or else into its base branch `base`; none where
/// only another branch, such as one cut from it, brought its Yard Log.
fn own_merge(
    git: &YardGit,
    tree: &Path,
    branch: &str,
    base: &str,
    root: &RootFile,
) -> Result<Option<Time>, YardStoreError> {
    let merge = match git.own_merge(tree, "HEAD", branch, root)? {
        None if git.holds(tree, base, root)? => git.own_merge(tree, base, branch, root)?,
        merge => merge,
    };
    Ok(merge.map(|merge| merge.at))
}

impl Plan {
    /// Writes each Assembly's labels file, binding each node of its approved spec diff to the
    /// label `bindings`, the specification's after the publish, give it, or last gave it where
    /// the spec diff removed it: a departed binding keeps its labels.
    ///
    /// # Errors
    ///
    /// A labels file cannot be written; those written before it stay.
    pub fn label(self, bindings: &Bindings) -> Result<Vec<Labeled>, String> {
        let mut labeled = Vec::new();
        for Labeling { store, log, label } in self.0 {
            let nodes = approved_nodes(&log).into_iter().filter_map(|key| {
                let node = Key::parse(&key).ok()?;
                let label = bindings.get(node).map(|binding| binding.label.to_string());
                Some(Bound { node, label })
            });
            let labels = Labels::new(log.root.key, label, nodes.collect());
            let path = store
                .write_labels(&labels)
                .map_err(|error| error.to_string())?
                .unwrap_or_else(|| format!("{}/{LABELS}", store.folder_rel()));
            let name = log.assembly().map(|assembly| assembly.name.clone());
            labeled.push(Labeled {
                key: log.root.key.to_string(),
                name: name.unwrap_or_default(),
                label: label.to_string(),
                path,
            });
        }
        Ok(labeled)
    }
}
