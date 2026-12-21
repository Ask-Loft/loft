//! What a spec change reaches in the approved specification (the Feature "See a spec change"): the
//! size of the base, each Feature the change touches beside those it leaves, with the criteria it
//! held and those added, changed and removed; the Components behind the touched Features with the
//! other Features that rely on them; the accepted decisions on what it touches; and the tests
//! linked to what it changes or removes.

use std::collections::{BTreeMap, BTreeSet};

use loftspec::compare::diff::{content_changes, decision_changes};
use loftspec::identity::Key;
use loftspec::inspect::trace::{Evidence, Trace};
use loftspec::kind::NodeKind;
use loftspec::model::decision::{NodeRef, StateKind};
use loftspec::model::document::Document;
use loftspec::model::edge::{Edge, EdgeKind, EdgeTarget};
use serde_json::{Value, json};

use super::super::graph_copies::Copies;
use super::{Walked, entry, marks};

/// The impact of the change from `base` to `document`, whose tests `trace` links.
pub fn impact(base: &Document, document: &Document, trace: &Trace) -> Value {
    let (now, then) = (Walked::of(document), Walked::of(base));
    let changes = content_changes(base, document);
    let lists = [&changes.added, &changes.changed, &changes.removed];
    let mut marked = marks(lists.map(Vec::as_slice));
    marked.extend(Copies::of(base, document).marks());
    let reach = Reach {
        base,
        document,
        now: &now,
        then: &then,
        touched: touched(&marked, &now, &then),
        marked,
    };
    json!({
        "base": {
            "features": then.count(NodeKind::Feature),
            "requirements": then.count(NodeKind::Requirement),
            "criteria": then.count(NodeKind::Criterion),
        },
        "products": reach.products(),
        "components": reach.components(),
        "decisions": reach.decisions(),
        "tests": reach.tests(trace),
    })
}

/// Each Feature that is marked, or that holds a node that is.
fn touched(marked: &BTreeMap<Key, &'static str>, now: &Walked, then: &Walked) -> BTreeSet<Key> {
    (marked.keys())
        .filter_map(|key| above(*key, NodeKind::Feature, now, then))
        .collect()
}

/// The node of `kind` that holds the node `key`, itself or the nearest above it.
fn above(key: Key, kind: NodeKind, now: &Walked, then: &Walked) -> Option<Key> {
    let mut at = Some(key);
    while let Some(key) = at {
        let found = entry(&key, now, then)?;
        if found.kind == kind {
            return Some(key);
        }
        at = found.parent;
    }
    None
}

impl Walked {
    /// The number of nodes of `kind` the document itself holds, leaving out its copies'.
    fn count(&self, kind: NodeKind) -> usize {
        let entries = self.entries.values();
        entries
            .filter(|entry| entry.kind == kind && entry.document.is_none())
            .count()
    }
}

/// The criteria of one Feature: those the base held, and those the change adds, changes and
/// removes.
#[derive(Default)]
struct Criteria {
    held: usize,
    added: usize,
    changed: usize,
    removed: usize,
}

/// A change and the documents it lies between, with the Features it touches.
struct Reach<'a> {
    base: &'a Document,
    document: &'a Document,
    now: &'a Walked,
    then: &'a Walked,
    marked: BTreeMap<Key, &'static str>,
    touched: BTreeSet<Key>,
}

impl Reach<'_> {
    /// A node by its key, label and name.
    fn named(&self, key: &Key) -> Value {
        let found = entry(key, self.now, self.then);
        json!({
            "key": key.to_string(),
            "label": found.and_then(|entry| entry.label.clone()),
            "name": found.map(|entry| entry.name.clone()),
        })
    }

    /// Each node of `kind`, in the tree's order, then those only the base holds.
    fn every(&self, kind: NodeKind) -> Vec<Key> {
        let gone = (self.then.order.iter()).filter(|key| !self.now.holds(key));
        (self.now.order.iter().chain(gone))
            .filter(|key| entry(key, self.now, self.then).is_some_and(|entry| entry.kind == kind))
            .copied()
            .collect()
    }

    /// Each Product with the numbers of Features and criteria the base held beneath it; one that
    /// holds a Feature touched lists its Features.
    fn products(&self) -> Vec<Value> {
        let criteria = self.criteria();
        let product = |key: Key| above(key, NodeKind::Product, self.now, self.then);
        let mut features: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        for feature in self.every(NodeKind::Feature) {
            if let Some(product) = product(feature) {
                features.entry(product).or_default().push(feature);
            }
        }
        (self.every(NodeKind::Product).iter())
            .map(|key| {
                let its = features.get(key).map_or(&[][..], Vec::as_slice);
                let mut product = self.named(key);
                let held = (its.iter()).filter(|feature| self.then.holds(feature));
                product["held"] = json!(held.count());
                let sums = its.iter().filter_map(|feature| criteria.get(feature));
                product["criteria"] = json!(sums.map(|each| each.held).sum::<usize>());
                if its.iter().any(|feature| self.touched.contains(feature)) {
                    let listed = its.iter().map(|key| self.feature(key, criteria.get(key)));
                    product["features"] = listed.collect();
                }
                product
            })
            .collect()
    }

    /// A Feature with its change, whether the change touches it, and the numbers of its criteria.
    fn feature(&self, key: &Key, criteria: Option<&Criteria>) -> Value {
        let none = Criteria::default();
        let criteria = criteria.unwrap_or(&none);
        let mut feature = self.named(key);
        feature["change"] = json!(self.marked.get(key));
        feature["touched"] = json!(self.touched.contains(key));
        feature["criteria"] = json!({
            "held": criteria.held,
            "added": criteria.added,
            "changed": criteria.changed,
            "removed": criteria.removed,
        });
        feature
    }

    /// The criteria of each Feature, by its key.
    fn criteria(&self) -> BTreeMap<Key, Criteria> {
        let mut criteria: BTreeMap<Key, Criteria> = BTreeMap::new();
        let feature = |key: Key| above(key, NodeKind::Feature, self.now, self.then);
        for key in self.every(NodeKind::Criterion) {
            let Some(feature) = feature(key) else {
                continue;
            };
            let its = criteria.entry(feature).or_default();
            its.held += usize::from(self.then.holds(&key));
            match self.marked.get(&key).copied() {
                Some("added") => its.added += 1,
                Some("changed") => its.changed += 1,
                Some("removed") => its.removed += 1,
                _ => {}
            }
        }
        criteria
    }

    /// Each Component that a touched Feature realizes, that the change marks or marks a node of,
    /// or that provides or requires an Interface the change marks: with its change, the touched
    /// Features and the other Features that realize it.
    fn components(&self) -> Vec<Value> {
        let holding = |kind: NodeKind| -> BTreeSet<Key> {
            (self.marked.keys())
                .filter_map(|key| above(*key, kind, self.now, self.then))
                .collect()
        };
        let mut wanted = holding(NodeKind::Component);
        let interfaces = holding(NodeKind::Interface);
        // What realized a Component before the change relied on it too.
        let joined: BTreeSet<(EdgeKind, Key, Key)> = (self.document.edges.iter())
            .chain(&self.base.edges)
            .filter_map(|edge| match edge.target() {
                EdgeTarget::Element(target) => {
                    Some((edge.kind(), edge.source().key(), target.key()))
                }
                EdgeTarget::Former(_) => None,
            })
            .collect();
        let mut realizing: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        for (kind, from, to) in joined {
            if kind == EdgeKind::Realizes {
                realizing.entry(to).or_default().push(from);
            } else if matches!(kind, EdgeKind::Provides | EdgeKind::Requires)
                && interfaces.contains(&to)
            {
                wanted.insert(from);
            }
        }
        let by_touched = |features: &[Key]| features.iter().any(|key| self.touched.contains(key));
        wanted.extend((realizing.iter()).filter_map(|(key, by)| by_touched(by).then_some(key)));
        (self.every(NodeKind::Component).iter())
            .filter(|key| wanted.contains(key))
            .map(|key| {
                let features = realizing.get(key).map_or(&[][..], Vec::as_slice);
                let (touched, others): (Vec<&Key>, Vec<&Key>) =
                    (features.iter()).partition(|feature| self.touched.contains(feature));
                let list = |keys: Vec<&Key>| -> Vec<Value> {
                    keys.into_iter().map(|key| self.named(key)).collect()
                };
                let mut component = self.named(key);
                component["change"] = json!(self.marked.get(key));
                component["touched"] = json!(list(touched));
                component["others"] = json!(list(others));
                component
            })
            .collect()
    }

    /// Each accepted decision the change leaves as it is, that the base held, with the nodes it
    /// decided on that the change reaches: one it marks, or one in a touched Feature the base held.
    fn decisions(&self) -> Vec<Value> {
        let changes = decision_changes(self.base, self.document);
        let left = |key: Key| {
            let mut lists = [&changes.added, &changes.changed].into_iter().flatten();
            !lists.any(|id| id.key() == key)
        };
        let reached = |key: &Key| {
            self.marked.contains_key(key)
                || above(*key, NodeKind::Feature, self.now, self.then)
                    .is_some_and(|key| self.touched.contains(&key) && self.then.holds(&key))
        };
        let mut on: BTreeMap<Key, Vec<Value>> = BTreeMap::new();
        for edge in &self.document.edges {
            let Edge::Subject {
                decision, subject, ..
            } = *edge
            else {
                continue;
            };
            let NodeRef::Held(node) = self.document.bindings.node(subject) else {
                continue;
            };
            let key = node.key();
            if reached(&key) {
                let mut node = self.named(&key);
                let found = entry(&key, self.now, self.then);
                node["kind"] = json!(found.map(|entry| entry.kind.as_str()));
                node["change"] = json!(self.marked.get(&key));
                on.entry(decision.key()).or_default().push(node);
            }
        }
        (self.document.decisions.iter())
            .filter(|decision| decision.state.kind() == StateKind::Accepted)
            .filter(|decision| left(decision.id.key()))
            .filter_map(|decision| {
                let label = self.document.bindings.label_of(decision.id);
                Some(json!({
                    "key": decision.id.key().to_string(),
                    "label": label.map(|label| label.to_string()),
                    "name": decision.title,
                    "on": on.remove(&decision.id.key())?,
                }))
            })
            .collect()
    }

    /// Each node the change changes or removes that `trace` links, with its tests; none for one
    /// linked `unverified`.
    fn tests(&self, trace: &Trace) -> Vec<Value> {
        (trace.links.iter())
            .filter(|link| matches!(self.marked.get(&link.node), Some(&"changed" | &"removed")))
            .filter_map(|link| {
                let Evidence::Tests(tests) = &link.evidence else {
                    return None;
                };
                let mut node = self.named(&link.node);
                let tests = tests.iter();
                let tests = tests.map(|test| json!({ "file": test.file, "name": test.name }));
                node["tests"] = tests.collect();
                Some(node)
            })
            .collect()
    }
}
