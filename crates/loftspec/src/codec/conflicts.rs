//! Conflict records between the tree and the model: collected from every record that holds a
//! `conflicts` list when the tree is resolved, and attached back to those records when the
//! document is written, each side in the shape the field it names takes (AC-860).

use std::collections::BTreeMap;

use super::files::Tree;
use super::files::node_files::filed_in_order;
use super::record::{ConflictRec, Rec, Val};
use super::schema::{self, Item, Kind, Shape, SideShape, field, side_shape};
use crate::identity::Key;
use crate::ids::{
    CategoryId, ConsequenceId, DecisionId, DriverId, ElementId, NodeId, OptionId, TagId, TermId,
};
use crate::model::conflict::{Conflict, ConflictOwner, ConflictValue, FieldPath};
use crate::paths::{Role, SpecPath};

/// Every conflict the tree holds, in document order: the manifest's, each Product file's
/// followed by its Feature files' in document order, the root Component files' and the decision
/// files' in the order of their file names, the tag, category and term registries', and the
/// bindings' last; within one file, in the order the file holds them.
pub(super) fn collect(tree: &Tree) -> Vec<Conflict> {
    let mut conflicts = Vec::new();
    let records = || {
        tree.files
            .values()
            .flat_map(|(_, content)| content.records())
    };
    if !records().any(holds_conflict) {
        return conflicts;
    }
    for path in in_document_order(tree) {
        for record in tree.files[path].1.records() {
            collect_from(record, &mut conflicts);
        }
    }
    conflicts
}

/// Whether a record, or a record inside it, holds a conflict.
fn holds_conflict(record: &Rec) -> bool {
    !record.conflicts.is_empty() || record.children().any(holds_conflict)
}

/// The tree's paths in document order. A Product or Feature file that no list reaches, which
/// only a tree the reader refuses holds, follows the others in path order.
fn in_document_order(tree: &Tree) -> Vec<&SpecPath> {
    let filed: BTreeMap<&SpecPath, usize> = (filed_in_order(tree).into_iter().enumerate())
        .map(|(at, filed)| (filed.path, at))
        .collect();
    let mut paths: Vec<&SpecPath> = tree.files.keys().collect();
    paths.sort_by_key(|path| {
        let rank = match &tree.files[*path].0 {
            Role::Manifest => 0,
            Role::Product { .. } | Role::Feature { .. } => 1,
            Role::Component { .. } => 2,
            Role::Interface { .. } => 3,
            Role::Decision { .. } => 4,
            Role::Tags => 5,
            Role::Categories => 6,
            Role::Terms => 7,
            Role::Labels => 8,
            // Kept as their bytes, these hold no conflict.
            Role::Lint | Role::Monitoring | Role::Copy { .. } => 9,
        };
        (rank, filed.get(*path).copied().unwrap_or(usize::MAX), *path)
    });
    paths
}

/// The conflicts of `record` and of every record inside it, in the order the file holds them: a
/// record writes its `conflicts` after every other field, so after those of the records inside it.
fn collect_from(record: &Rec, conflicts: &mut Vec<Conflict>) {
    for child in record.children() {
        collect_from(child, conflicts);
    }
    if let Some(owner) = conflict_owner(record) {
        for conflict in &record.conflicts {
            let [base, ours, theirs] = conflict.sides().map(|(_, side)| side.map(value));
            conflicts.push(Conflict {
                owner,
                field: FieldPath::new(&conflict.field),
                base,
                ours,
                theirs,
            });
        }
    }
}

/// The owner of the conflicts a record holds, by its kind and its key: the node, the decision,
/// the part of a decision or the registry entry it is, the manifest or the bindings; none for a
/// record of a kind that holds no conflicts, or a keyed record without a key.
#[must_use]
pub fn conflict_owner(record: &Rec) -> Option<ConflictOwner> {
    let key = || Key::parse(record.text(field::KEY)?).ok();
    Some(match (record.kind, record.kind.node_kind()) {
        (Kind::Manifest, _) => ConflictOwner::Manifest,
        (Kind::Labels, _) => ConflictOwner::Labels,
        (_, Some(kind)) => ConflictOwner::Element(ElementId::Node(NodeId::new(kind, key()?))),
        (Kind::Decision, _) => ConflictOwner::Element(ElementId::Decision(DecisionId::new(key()?))),
        (Kind::Option, _) => ConflictOwner::Option(OptionId::new(key()?)),
        (Kind::Driver, _) => ConflictOwner::Driver(DriverId::new(key()?)),
        (Kind::Consequence, _) => ConflictOwner::Consequence(ConsequenceId::new(key()?)),
        (Kind::TagEntry, _) => ConflictOwner::Tag(TagId::new(key()?)),
        (Kind::CategoryEntry, _) => ConflictOwner::Category(CategoryId::new(key()?)),
        (Kind::TermEntry, _) => ConflictOwner::Term(TermId::new(key()?)),
        _ => return None,
    })
}

fn value(val: &Val) -> ConflictValue {
    match val {
        Val::Null { .. } => ConflictValue::Deleted,
        Val::Scalar { text, .. } => ConflictValue::Scalar(text.clone()),
        Val::Ext { value, .. } => ConflictValue::Ext(value.clone()),
        Val::List(items) => ConflictValue::List(items.iter().map(value).collect()),
        Val::Record(record) => ConflictValue::Record(
            record
                .fields
                .iter()
                .map(|(name, inner)| ((*name).to_owned(), value(inner)))
                .collect(),
        ),
    }
}

/// Gives each record of the tree that holds conflicts its `conflicts` list.
pub(super) fn attach(tree: &mut Tree, conflicts: &[Conflict]) {
    if conflicts.is_empty() {
        return;
    }
    let mut by_owner: BTreeMap<ConflictOwner, Vec<&Conflict>> = BTreeMap::new();
    for conflict in conflicts {
        by_owner.entry(conflict.owner).or_default().push(conflict);
    }
    for (_, content) in tree.files.values_mut() {
        for record in content.records_mut() {
            attach_to(record, &by_owner);
        }
    }
}

fn attach_to(record: &mut Rec, by_owner: &BTreeMap<ConflictOwner, Vec<&Conflict>>) {
    if let Some(list) = conflict_owner(record).and_then(|owner| by_owner.get(&owner)) {
        let kind = record.kind;
        record.conflicts = list.iter().map(|conflict| rec(conflict, kind)).collect();
    }
    for child in record.children_mut() {
        attach_to(child, by_owner);
    }
}

/// A conflict as the record its host holds.
pub(super) fn rec(conflict: &Conflict, host: Kind) -> ConflictRec {
    let shape = side_shape(host, conflict.field.as_str()).expect("a conflict the reader checked");
    let sides = [&conflict.base, &conflict.ours, &conflict.theirs];
    ConflictRec::new(
        conflict.field.as_str(),
        sides.map(|side| side.as_ref().map(|side| side_val(side, shape))),
    )
}

fn side_val(side: &ConflictValue, shape: SideShape) -> Val {
    match (shape, side) {
        (_, ConflictValue::Deleted) => Val::Null {
            position: crate::base::yaml::Position::new(1, 1),
        },
        (_, ConflictValue::Ext(value)) => Val::Ext {
            value: value.clone(),
            position: crate::base::yaml::Position::new(1, 1),
        },
        (SideShape::Field(Shape::List(item)), ConflictValue::List(items)) => {
            Val::List(items.iter().map(|each| item_val(each, item)).collect())
        }
        (SideShape::Field(Shape::One(item)), _) => item_val(side, item),
        _ => scalar_val(side),
    }
}

fn item_val(value: &ConflictValue, item: Item) -> Val {
    match (item, value) {
        (Item::Record(kind), ConflictValue::Record(fields)) => record_val(kind, fields),
        (
            Item::NodeRef | Item::Scalar(super::schema::Scalar::Ref(_)),
            ConflictValue::Record(fields),
        ) => {
            let kind = super::record::reference_kind(fields.iter().map(|(name, _)| name.as_str()));
            record_val(kind, fields)
        }
        _ => scalar_val(value),
    }
}

fn record_val(kind: Kind, fields: &[(String, ConflictValue)]) -> Val {
    let mut record = Rec::new(kind);
    for (name, inner) in fields {
        let (_, field) = schema::field_of(kind, name).expect("a field the reader checked");
        record.set(field.name, side_val(inner, SideShape::Field(field.shape)));
    }
    Val::Record(record)
}

fn scalar_val(value: &ConflictValue) -> Val {
    match value {
        ConflictValue::Scalar(text) => Val::scalar(text),
        _ => unreachable!("a scalar the reader checked"),
    }
}
