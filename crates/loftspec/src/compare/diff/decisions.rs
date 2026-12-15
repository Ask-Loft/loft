//! The decisions one document added, changed and removed against its base, and the subjects each
//! gained and lost (the `loft status` and See a spec change Features). A decision's subjects are
//! `subject` edges of its document, not fields of the decision, so they are compared beside it. A
//! node that `loft fmt` names by its former label once it leaves the document is the same node
//! as before: each former label a binding, live or departed, resolves is read as its node before
//! the two versions are compared, in a decision's subjects, drivers and consequences alike.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::identity::Key;
use crate::ids::{DecisionId, ElementId};
use crate::model::bindings::Bindings;
use crate::model::decision::{Decision, DriverPayload, NodeRef};
use crate::model::document::Document;
use crate::model::edge::{Edge, EdgeKind, SubjectRole};

/// A node a decision names as a subject, and the role it gives it.
pub type Subject = (NodeRef, SubjectRole);

/// The subjects one decision gained and lost.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubjectChange {
    pub gained: BTreeSet<Subject>,
    pub lost: BTreeSet<Subject>,
}

/// The decisions a document added, changed and removed against its base: the added and changed
/// in the document's order, the removed in the base's; and the subjects each of them gained and
/// lost, where it gained or lost one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecisionChanges {
    pub added: Vec<DecisionId>,
    pub changed: Vec<DecisionId>,
    pub removed: Vec<DecisionId>,
    pub subjects: BTreeMap<DecisionId, SubjectChange>,
}

impl DecisionChanges {
    /// Whether the document holds every decision of its base unchanged and no other.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.changed.is_empty() && self.removed.is_empty()
    }
}

/// The decisions `document` added, changed and removed against `base`. A decision changed where
/// its record, its subjects or its `mentions` entries differ, once each former label is read as
/// the node it names.
#[must_use]
pub fn decision_changes(base: &Document, document: &Document) -> DecisionChanges {
    let (then, now) = (Read::of(base), Read::of(document));
    let mut changes = DecisionChanges::default();
    for decision in &document.decisions {
        let id = decision.id;
        let list = match then.decisions.get(&id) {
            None => &mut changes.added,
            Some(was)
                if *was != now.decisions[&id]
                    || then.subjects(id) != now.subjects(id)
                    || then.written.get(&id) != now.written.get(&id) =>
            {
                &mut changes.changed
            }
            Some(_) => continue,
        };
        list.push(id);
    }
    changes.removed = (base.decisions.iter())
        .map(|decision| decision.id)
        .filter(|id| !now.decisions.contains_key(id))
        .collect();
    let decided = changes.added.iter().chain(&changes.changed);
    for id in decided.chain(&changes.removed) {
        let (was, is) = (then.subjects(*id), now.subjects(*id));
        let change = SubjectChange {
            gained: is.difference(was).copied().collect(),
            lost: was.difference(is).copied().collect(),
        };
        if !change.gained.is_empty() || !change.lost.is_empty() {
            changes.subjects.insert(*id, change);
        }
    }
    changes
}

/// A document's decisions, each former label read as its node, by ID, each one's subjects, and
/// the other edges each one's record writes: its `mentions`.
struct Read<'a> {
    decisions: BTreeMap<DecisionId, Cow<'a, Decision>>,
    subjects: BTreeMap<DecisionId, BTreeSet<Subject>>,
    written: BTreeMap<DecisionId, BTreeSet<(EdgeKind, Key)>>,
    none: BTreeSet<Subject>,
}

impl<'a> Read<'a> {
    fn of(document: &'a Document) -> Self {
        let bindings = &document.bindings;
        let mut subjects: BTreeMap<DecisionId, BTreeSet<Subject>> = BTreeMap::new();
        for edge in &document.edges {
            if let Edge::Subject {
                decision,
                subject,
                role,
            } = *edge
            {
                let subject = (bindings.node(subject), role);
                subjects.entry(decision).or_default().insert(subject);
            }
        }
        let written = (super::written(document).into_iter())
            .filter_map(|(from, edges)| match from {
                ElementId::Decision(decision) => Some((decision, edges)),
                ElementId::Node(_) => None,
            })
            .collect();
        Self {
            decisions: (document.decisions.iter())
                .map(|decision| (decision.id, normalized(decision, bindings)))
                .collect(),
            subjects,
            written,
            none: BTreeSet::new(),
        }
    }

    /// The subjects of the decision `id`, none where it names none or the document lacks it.
    fn subjects(&self, id: DecisionId) -> &BTreeSet<Subject> {
        self.subjects.get(&id).unwrap_or(&self.none)
    }
}

/// `decision` with each former label of its drivers and consequences read as its node, cloned
/// only where it names a node by a former label.
fn normalized<'a>(decision: &'a Decision, bindings: &Bindings) -> Cow<'a, Decision> {
    if !(decision.named()).any(|reference| matches!(reference, NodeRef::Former(_))) {
        return Cow::Borrowed(decision);
    }
    let mut decision = decision.clone();
    for driver in &mut decision.drivers {
        if let DriverPayload::Subject { subject } = &mut driver.payload {
            *subject = bindings.node(*subject);
        }
    }
    for consequence in &mut decision.consequences {
        consequence.subject = consequence.subject.map(|subject| bindings.node(subject));
    }
    Cow::Owned(decision)
}
