//! Label allocation at publish (F-28, RQ-7, RQ-8, RQ-63): every node of a kind that takes a
//! label prefix, and every decision, gets the next label of its prefix, in document order, from
//! counters that never rewind and never give out a label again. A key that came back takes back
//! the label it departed with, and the binding of a key that left is marked departed.

use crate::model::bindings::LabelChange;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::identity::{Key, Label, LabelPrefix};
use crate::ids::{DecisionId, ElementId};
use crate::model::bindings::Binding;
use crate::model::decision::StateKind;
use crate::model::document::Document;
use crate::model::hash::decision_history_hash;
use crate::model::node::Node;
use crate::model::validate::decisions::{all_former_labels, edge_subjects, former_labels_of};
use crate::slug::Slug;

/// A label a publish gave an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allocated {
    pub label: Label,
    pub element: ElementId,
}

/// What a publish did to the labels: each label it gave back to a key that came back, each label
/// it allocated, and each binding it marked departed, in the order it did them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Allocation {
    pub given_back: Vec<Allocated>,
    pub allocated: Vec<Allocated>,
    pub departed: Vec<Allocated>,
}

/// A label a publish would give back to a key that came back, which decisions of the tree still
/// name under `formerLabel`: given back, the label would name the node again, and each such
/// reference with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedAsFormer {
    pub label: Label,
    pub decisions: Vec<DecisionId>,
}

impl fmt::Display for NamedAsFormer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys: Vec<String> = self.decisions.iter().map(ToString::to_string).collect();
        write!(
            formatter,
            "the publish would give back {}, which the decision {} names under `formerLabel`; \
             formatting writes each such reference as the node's key",
            self.label,
            keys.join(", ")
        )
    }
}

/// Each label a publish of `document` would give back that a decision names under
/// `formerLabel`, in label order, with the decisions that name it in document order; `elements`
/// are the document's elements in the order labels are allocated.
pub(super) fn named_as_former(document: &Document, elements: &[ElementId]) -> Vec<NamedAsFormer> {
    let carried: BTreeSet<Key> = elements.iter().map(|element| element.key()).collect();
    let returning: BTreeSet<Label> = (document.bindings.departed())
        .filter(|binding| carried.contains(&binding.element.key()))
        .flat_map(Binding::labels)
        .collect();
    if returning.is_empty() {
        return Vec::new();
    }
    let subjects = edge_subjects(&document.edges);
    let mut named: BTreeMap<Label, Vec<DecisionId>> = BTreeMap::new();
    for decision in &document.decisions {
        for label in former_labels_of(&subjects, decision).filter(|label| returning.contains(label))
        {
            let decisions = named.entry(label).or_default();
            if !decisions.contains(&decision.id) {
                decisions.push(decision.id);
            }
        }
    }
    named
        .into_iter()
        .map(|(label, decisions)| NamedAsFormer { label, decisions })
        .collect()
}

/// Settles every binding a publish settles: gives each key that came back its departed label,
/// allocates as [`allocate`] does, then marks departed the binding of each key the document no
/// longer holds. No binding is removed.
pub fn publish_labels(document: &mut Document) -> Allocation {
    let elements = elements_in_order(document);
    publish_labels_in(document, &elements)
}

/// Settles every binding as [`publish_labels`] does, given the document's elements in the order
/// labels are allocated.
pub(super) fn publish_labels_in(document: &mut Document, elements: &[ElementId]) -> Allocation {
    let given_back = restore_departed(document, elements);
    let allocated = allocate_in(document, elements);
    let held: BTreeSet<Key> = elements.iter().map(|element| element.key()).collect();
    let leaving: Vec<Allocated> = document
        .bindings
        .live()
        .filter(|binding| !held.contains(&binding.element.key()))
        .map(|binding| Allocated {
            label: binding.label,
            element: binding.element,
        })
        .collect();
    for gone in &leaving {
        document
            .bindings
            .change(gone.element, LabelChange::Depart)
            .expect("a live binding is bound");
    }
    Allocation {
        given_back,
        allocated,
        departed: leaving,
    }
}

/// Gives each element without a label of its kind's prefix the next label of that prefix, and
/// reports what it gave, in the order given. An element whose binding is departed is given that
/// binding back first, as [`publish_labels`] gives it.
///
/// The counters are first raised above every live label, alias and former label, so a counter
/// never rewinds and no label is given out twice (AC-25, AC-26, AC-722). Nodes come in document
/// order: the Products in the manifest's order, then the root Components by file name (AC-24,
/// AC-262), each parent before its children; the decisions follow by file name. An element whose
/// label has another kind's prefix is relabeled, its previous label kept as an alias (RQ-63).
pub fn allocate(document: &mut Document) -> Vec<Allocated> {
    let elements = elements_in_order(document);
    restore_departed(document, &elements);
    allocate_in(document, &elements)
}

/// Gives each of `elements` whose binding is departed that binding back, and reports each label
/// it gave back that has the element's own prefix: one of another prefix is relabeled by
/// allocation.
fn restore_departed(document: &mut Document, elements: &[ElementId]) -> Vec<Allocated> {
    let mut given_back = Vec::new();
    for &element in elements {
        let key = element.key();
        if !document
            .bindings
            .get(key)
            .is_some_and(|binding| binding.departed)
        {
            continue;
        }
        let restored = document.bindings.change(element, LabelChange::Restore);
        restored.expect("a departed binding is bound");
        let label = document.bindings.label_of_key(key);
        if let Some(label) = label.filter(|label| Some(label.prefix()) == element.label_prefix()) {
            given_back.push(Allocated { label, element });
        }
    }
    given_back
}

/// Allocates over `elements`, in their order, none of whose bindings is departed.
fn allocate_in(document: &mut Document, elements: &[ElementId]) -> Vec<Allocated> {
    raise_counters(document);
    let mut allocated = Vec::new();
    for &element in elements {
        let Some(prefix) = element.label_prefix() else {
            continue;
        };
        let current = document.bindings.label_of(element);
        if current.is_some_and(|label| label.prefix() == prefix) {
            continue;
        }
        let label = next_label(document, prefix);
        let bound = match current {
            Some(_) => document
                .bindings
                .change(element, LabelChange::Relabel(label)),
            None => document.bindings.bind(element, label),
        };
        bound.expect("a fresh label of the element's own prefix binds");
        allocated.push(Allocated { label, element });
    }
    allocated
}

/// Records in each decision's binding the kind of its state, with its decision history hash for
/// a decision that is not proposed, and removes both from the binding of each departed decision.
pub fn record_decisions(document: &mut Document) {
    for decision in &document.decisions {
        let kind = decision.state.kind();
        let history = (kind != StateKind::Proposed).then(|| decision_history_hash(decision));
        let recorded = document.bindings.change(
            decision.id,
            LabelChange::Published {
                state: Some(kind),
                history,
            },
        );
        recorded.expect("every decision has a binding after allocation");
    }
    let departed: Vec<ElementId> = (document.bindings.departed())
        .map(|binding| binding.element)
        .filter(|element| matches!(element, ElementId::Decision(_)))
        .collect();
    for element in departed {
        let cleared = document.bindings.change(
            element,
            LabelChange::Published {
                state: None,
                history: None,
            },
        );
        cleared.expect("a departed binding is bound");
    }
}

fn raise_counters(document: &mut Document) {
    let Document {
        bindings,
        counters,
        edges,
        decisions,
        ..
    } = document;
    let live = bindings.iter().flat_map(Binding::every_label);
    counters.raise_all(live.chain(all_former_labels(edges, decisions)));
}

fn next_label(document: &mut Document, prefix: LabelPrefix) -> Label {
    let label = Label::new(prefix, document.counters.next(prefix));
    document.counters.raise(label);
    label
}

/// The byte order of the files `a` and `b` name, `<slug>.yaml`, which the reader follows: it puts
/// `a-b` before `a`, since a hyphen sorts before the dot.
fn by_file_name(a: &Slug, b: &Slug) -> std::cmp::Ordering {
    let file = |slug: &Slug| [slug.as_str().as_bytes(), b".yaml"].concat();
    file(a).cmp(&file(b))
}

/// Every node, then every decision, in the order labels are allocated: the Products, the root
/// Components and the Interfaces, each in the order of their file names, then the decisions.
pub(super) fn elements_in_order(document: &Document) -> Vec<ElementId> {
    let mut elements = Vec::new();
    let mut visit = |node: Node<'_>| {
        if let Some(id) = node.id() {
            elements.push(ElementId::Node(id));
        }
    };
    for product in &document.products {
        Node::Product(product).walk(&mut visit);
    }
    let mut components: Vec<_> = document.components.iter().collect();
    components.sort_by(|a, b| by_file_name(&a.slug, &b.slug));
    for root in components {
        Node::Component(&root.component).walk(&mut visit);
    }
    let mut interfaces: Vec<_> = document.interfaces.iter().collect();
    interfaces.sort_by(|a, b| by_file_name(&a.slug, &b.slug));
    for interface in interfaces {
        Node::Interface(interface).walk(&mut visit);
    }
    let mut decisions: Vec<_> = document.decisions.iter().collect();
    decisions.sort_by(|a, b| by_file_name(&a.slug, &b.slug));
    elements.extend(
        decisions
            .into_iter()
            .map(|decision| ElementId::Decision(decision.id)),
    );
    elements
}
