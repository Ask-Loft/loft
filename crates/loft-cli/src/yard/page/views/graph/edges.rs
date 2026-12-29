//! The edges a `spec-change` view's diagram draws between its boxes (the See a spec change
//! Feature): `realizes`, `provides` and `requires` as the tree holds them, and as the base did
//! where the branch removed one of their ends, and each drawn decision's subject edges; and,
//! beside them, the `mentions` between what it draws, which it draws none of.

use std::collections::BTreeSet;

use loftspec::identity::Key;
use loftspec::model::bindings::Bindings;
use loftspec::model::decision::NodeRef;
use loftspec::model::document::Document;
use loftspec::model::edge::{Edge, EdgeKind, EdgeTarget};
use serde_json::{Value, json};

use super::{Decided, Documents};

/// The `realizes`, `provides` and `requires` edges between boxes drawn, as the tree holds them,
/// and as the base did where the branch removed one of their ends; and the subject edges from each decision drawn
/// to the box of each node it names, where that box is drawn: an added or changed decision's as
/// the tree holds them, and a removed decision's as the base did.
pub(super) fn edges(shown: &[Key], decided: &[Decided], documents: &Documents<'_>) -> Value {
    let Documents {
        base,
        document,
        now,
        ..
    } = *documents;
    let drawn: BTreeSet<Key> = shown.iter().copied().collect();
    let held = |removed: bool| -> BTreeSet<Key> {
        decided
            .iter()
            .filter(|decision| decision.removed == removed)
            .map(|decision| decision.key)
            .collect()
    };
    let (in_tree, in_base) = (held(false), held(true));
    // A base edge between two nodes the tree holds is the tree's to draw, or not.
    let both_held = |edge: &&Edge| {
        linked(edge).is_some_and(|(from, to, _)| [from, to].iter().all(|key| now.holds(key)))
    };
    let tree = (document.edges.iter())
        .filter_map(|edge| drawn_edge(edge, &drawn, &in_tree, &document.bindings));
    let gone = (base.edges.iter())
        .filter(|edge| !both_held(edge))
        .filter_map(|edge| drawn_edge(edge, &drawn, &in_base, &base.bindings));
    let found: BTreeSet<Drawn> = tree.chain(gone).collect();
    let edges = found.into_iter().map(|(from, to, kind, role)| {
        let mut edge = json!({ "from": from, "to": to, "kind": kind });
        if let Some(role) = role {
            edge["role"] = json!(role);
        }
        edge
    });
    Value::Array(edges.collect())
}

/// The `mentions` edges, as the tree holds them, from a box or a decision drawn to another: each
/// a node's or a decision's prose referring to another by label. The diagram draws none of them;
/// a sub-assembly's part follows them to the nodes its own reference.
pub(super) fn mentions(shown: &[Key], decided: &[Decided], document: &Document) -> Value {
    let kept = decided.iter().filter(|decision| !decision.removed);
    let drawn: BTreeSet<Key> = (shown.iter().copied())
        .chain(kept.map(|decision| decision.key))
        .collect();
    let found: BTreeSet<(Key, Key)> = (document.edges.iter())
        .filter_map(|edge| match *edge {
            Edge::Mentions { source, target } => Some((source.key(), target.key())),
            _ => None,
        })
        .filter(|(from, to)| drawn.contains(from) && drawn.contains(to))
        .collect();
    let mentions = found.into_iter().map(
        |(from, to)| json!({ "from": from.to_string(), "to": to.to_string(), "kind": EdgeKind::Mentions.as_str() }),
    );
    Value::Array(mentions.collect())
}

/// An edge as the diagram draws it: from, to, its kind and a subject edge's role.
type Drawn = (String, String, &'static str, Option<&'static str>);

/// The ends and kind of a `realizes`, `provides` or `requires` edge, which joins two nodes.
fn linked(edge: &Edge) -> Option<(Key, Key, &'static str)> {
    let kind = edge.kind();
    if !matches!(
        kind,
        EdgeKind::Realizes | EdgeKind::Provides | EdgeKind::Requires
    ) {
        return None;
    }
    let EdgeTarget::Element(target) = edge.target() else {
        return None;
    };
    Some((edge.source().key(), target.key(), kind.as_str()))
}

/// `edge` as the diagram draws it, where both its ends are drawn: a `realizes`, `provides` or
/// `requires` edge between two boxes, or a subject edge from a decision drawn to the box of the
/// node it names.
fn drawn_edge(
    edge: &Edge,
    drawn: &BTreeSet<Key>,
    named: &BTreeSet<Key>,
    bindings: &Bindings,
) -> Option<Drawn> {
    if let Some((from, to, kind)) = linked(edge) {
        return (drawn.contains(&from) && drawn.contains(&to))
            .then(|| (from.to_string(), to.to_string(), kind, None));
    }
    match *edge {
        Edge::Subject {
            decision,
            subject,
            role,
        } if named.contains(&decision.key()) => {
            // A node named by its former label is the node the label's binding gives.
            let NodeRef::Held(node) = bindings.node(subject) else {
                return None;
            };
            let (from, to) = (decision.key(), node.key());
            drawn.contains(&to).then(|| {
                (
                    from.to_string(),
                    to.to_string(),
                    "subject",
                    Some(role.as_str()),
                )
            })
        }
        _ => None,
    }
}
