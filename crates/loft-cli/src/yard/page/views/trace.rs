//! The `trace` view: the counts and outcome of the document `loft reconcile` prints, with the
//! criteria under each Feature or Interface whose file the branch added or changed against
//! the base revision. A main Assembly's view covers too each Feature or Interface that holds a
//! criterion of its whole approved spec diff, though the base now holds it as a sub-assembly merged
//! it (the Feature "Ship a split feature"). Each gives its Requirements with their statements. Each
//! criterion names its Requirement and records how the branch changed it, its tests and its rules.
//! The view omits the repository-wide lists of tests and findings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use loftspec::base::content::statement::Statement;
use loftspec::change::publish::{ReadTree, RepoState};
use loftspec::identity::Key;
use loftspec::kind::NodeKind;
use loftspec::model::document::Document;
use loftspec::model::node::Node;
use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};

use crate::stop::Stop;
use crate::tree::opened::Opened;
use crate::tree::{base, reconcile, status};

/// What a `trace` view is computed over: the tree under `root`, opened, the repository's
/// `state`, the `base` revision, and the criteria it covers beside the branch's, `covered`.
pub struct Over<'a> {
    pub git: &'a GitCommand,
    pub root: &'a Path,
    pub opened: &'a Opened,
    pub state: RepoState,
    pub base: &'a str,
    pub covered: &'a BTreeSet<Key>,
}

/// The report of a `trace` view: the tree is read once, for the reconciliation, the nodes
/// changed since the base and the Features and Interfaces that hold them.
pub fn report(over: &Over<'_>) -> Result<Value, Stop> {
    let tree = ReadTree::read(&over.opened.files)?;
    let (document, sites) = (tree.document(), tree.sites());
    let read = reconcile::Read::of(&over.opened.store, document, sites)?;
    let reconciled = read.reconciled();
    let state = over.state.clone();
    let mut status = status::Report::of(&over.opened.store, &tree, || Ok(state))?;
    let base = base::read(over.git, over.root, over.base)?;
    let based = base.tree(over.base)?;
    status.compare(&based, &tree);
    let outcome = reconcile::outcome(None, &reconciled);
    let mut reconcile = read.json(&reconciled, &[], 0, outcome);
    let links = Links::of(read.unverified(), status.changes(), &reconcile);
    // The lists of the whole repository: each of the branch's criteria carries its own share.
    if let Some(fields) = reconcile.as_object_mut() {
        fields.remove("tests");
        fields.remove("findings");
    }
    let mut features = Vec::new();
    let mut interfaces = Vec::new();
    document.walk(&mut |node| {
        let owners = match node.kind() {
            NodeKind::Feature => &mut features,
            NodeKind::Interface => &mut interfaces,
            _ => return,
        };
        let Some(id) = node.id() else { return };
        // A deletion or move alone can change a file without changing any surviving criterion.
        let in_branch = sites
            .get(id.key())
            .is_some_and(|site| base.files.get(&site.path) != over.opened.files.get(&site.path));
        if in_branch || holds_any(node, over.covered) {
            owners.push(owner(document, node, &links));
        }
    });
    Ok(json!({
        "reconcile": reconcile,
        "base": based.revision,
        "commit": based.commit,
        "features": features,
        "interfaces": interfaces,
    }))
}

/// Whether `node` holds beneath it a criterion whose key is one of `keys`.
fn holds_any(node: Node<'_>, keys: &BTreeSet<Key>) -> bool {
    let mut holds = false;
    if !keys.is_empty() {
        node.walk(&mut |below| {
            holds |= below.kind() == NodeKind::Criterion
                && below.id().is_some_and(|id| keys.contains(&id.key()));
        });
    }
    holds
}

/// What each node's record carries beside its words, by its key: how it differs from the base, the
/// reason one linked `unverified` gives, and its tests and the rules of its findings from the whole
/// of what `loft reconcile` reported, before the report's lists are shortened.
struct Links<'a> {
    changes: BTreeMap<&'a str, &'static str>,
    unverified: BTreeMap<Key, String>,
    tests: BTreeMap<String, Vec<Value>>,
    rules: BTreeMap<String, Vec<Value>>,
}

impl<'a> Links<'a> {
    fn of(
        unverified: BTreeMap<Key, String>,
        changes: BTreeMap<&'a str, &'static str>,
        reconcile: &Value,
    ) -> Self {
        let mut tests: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for test in entries(reconcile, "tests") {
            let mut test = test.clone();
            if let Some(Value::String(key)) =
                test.as_object_mut().and_then(|test| test.remove("key"))
            {
                tests.entry(key).or_default().push(test);
            }
        }
        let mut rules: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for finding in entries(reconcile, "findings") {
            if let Some(key) = finding["key"].as_str() {
                rules
                    .entry(key.to_owned())
                    .or_default()
                    .push(finding["rule"].clone());
            }
        }
        Self {
            changes,
            unverified,
            tests,
            rules,
        }
    }
}

/// The entries of the list `name` of a reconcile document.
fn entries<'a>(reconcile: &'a Value, name: &str) -> &'a [Value] {
    reconcile[name].as_array().map_or(&[], Vec::as_slice)
}

/// A Feature or Interface with its Requirements and their criteria in document order.
fn owner(document: &Document, node: Node<'_>, links: &Links<'_>) -> Value {
    let mut requirements = Vec::new();
    let mut criteria = Vec::new();
    node.walk(&mut |below| {
        if let Node::Requirement(requirement) = below {
            let entry = requirement_entry(document, below, &requirement.statement);
            criteria.extend(criteria_of(document, below, &entry["key"], links));
            requirements.push(entry);
        }
    });
    let mut entry = named(document, node);
    entry["requirements"] = Value::Array(requirements);
    entry["criteria"] = Value::Array(criteria);
    entry
}

/// A Requirement by its key, label and sentence, and, in an EARS form, its form and its slots.
fn requirement_entry(document: &Document, node: Node<'_>, statement: &Statement) -> Value {
    let mut entry = named(document, node);
    if let Statement::Form(form) = statement {
        let (condition, system, shall) = form.parts();
        entry["statement"] = json!({
            "form": form.kind().as_str(),
            "condition": condition,
            "system": system,
            "shall": shall,
        });
    }
    entry
}

/// The criteria of a Requirement, each with the key of its Requirement.
fn criteria_of(
    document: &Document,
    node: Node<'_>,
    requirement: &Value,
    links: &Links<'_>,
) -> Vec<Value> {
    let mut criteria = Vec::new();
    node.walk(&mut |below| {
        if below.kind() == NodeKind::Criterion {
            criteria.push(criterion_entry(document, below, requirement, links));
        }
    });
    criteria
}

/// A criterion by its key, label and name, the key of its Requirement, how the branch changed it,
/// `added`, `changed` or null where it did neither, the reason it is linked `unverified`, where it
/// is, and its tests and the rules reported of it, each list empty where there are none.
fn criterion_entry(
    document: &Document,
    node: Node<'_>,
    requirement: &Value,
    links: &Links<'_>,
) -> Value {
    let mut entry = named(document, node);
    if let Some(reason) = node.id().and_then(|id| links.unverified.get(&id.key())) {
        entry["unverified"] = json!(reason);
    }
    entry["requirement"] = requirement.clone();
    let key = entry["key"].as_str().unwrap_or_default().to_owned();
    entry["change"] = json!(links.changes.get(key.as_str()));
    entry["tests"] = Value::Array(links.tests.get(&key).cloned().unwrap_or_default());
    entry["rules"] = Value::Array(links.rules.get(&key).cloned().unwrap_or_default());
    entry
}

fn named(document: &Document, node: Node<'_>) -> Value {
    let id = node.id();
    json!({
        "key": id.map(|id| id.key().to_string()),
        "label": id.and_then(|id| document.bindings.label_of(id)).map(|label| label.to_string()),
        "name": node.name(),
    })
}
