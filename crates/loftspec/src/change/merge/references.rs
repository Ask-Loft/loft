//! The references the tree merger's records hold that the reader resolves (F-32), in two passes.
//! [`repair_references`] runs once, before the merge places the records, since it can change a
//! record's kind: a field both sides changed apart, whose base value names a record both sides
//! deleted, takes a compatible value from the current inputs, preferring ours, and a reference
//! to such a record that only base gives is dropped. [`keep_referenced`] runs after, to a fixed
//! point: a record one side deleted and the other left as it was is kept, as the other side
//! holds it, with a conflict over `record`, while a record the merge keeps references it. Every
//! reference then names a record the merge keeps, but one that no place can take, which leaves
//! the result unreadable. The merge driver, which sees one file, runs neither.

use std::collections::{BTreeMap, BTreeSet};

use super::conflict::Side;
use super::exist::{Fate, keep};
use super::flat::{Flat, Parent};
use super::kind::{in_ours_kind, shaped_alike};
use super::place::Placed;
use super::record::carried;
use super::same::{first_copy, same};
use crate::codec::schema::{self, Item, Shape, SideShape, Target, side_shape};
use crate::codec::{ConflictRec, Rec, Val, holder_path, variant_holds};
use crate::identity::Key;

/// Repairs each reference that a merged record holds to a record both sides deleted. Prefer ours
/// where the field's shape and the holder's variant allow it. A record that neither side holds
/// as its merged kind loses the references that only base gives it, and takes ours' kind and
/// fields where it forms no variant without them.
pub(super) fn repair_references(records: &mut BTreeMap<Key, Rec>, sides: &[Flat; 3]) {
    let [base, ours, theirs] = sides;
    let gone = |key: &Key| {
        base.nodes.contains_key(key)
            && !ours.nodes.contains_key(key)
            && !theirs.nodes.contains_key(key)
    };
    for (key, record) in records {
        let (Some(left), Some(right)) = (ours.nodes.get(key), theirs.nodes.get(key)) else {
            continue;
        };
        let inputs = [&left.own, &right.own];
        let before = base.nodes.get(key).map(|node| &node.own);
        take_ours(record, before, inputs, &gone);
        if inputs.iter().any(|side| side.kind == record.kind) {
            continue;
        }
        drop_gone(record, &gone);
        if !variant_holds(record) {
            *record = in_ours_kind(*key, sides);
        }
    }
}

/// Drops each reference of `record` to a record `gone` says both sides deleted: the item of a
/// list that names it, or the field.
fn drop_gone(record: &mut Rec, gone: &impl Fn(&Key) -> bool) {
    let kind = record.kind;
    record.fields.retain_mut(|(name, value)| {
        let Some((_, field)) = schema::field_of(kind, name) else {
            return true;
        };
        let one = Shape::One(field.shape.item());
        if let Val::List(items) = value {
            items.retain(|item| !holds_gone(item, one, gone));
            return true;
        }
        !holds_gone(value, one, gone)
    });
}

/// Keeps every record a side deleted that a record the merge keeps references. Each kept record
/// is examined once, starting with the records the merge kept and following references until no
/// more records are kept.
pub(super) fn keep_referenced(
    records: &BTreeMap<Key, Rec>,
    fates: &mut BTreeMap<Key, Fate>,
    places: &BTreeMap<Key, Placed>,
) {
    let mut work: Vec<Key> = kept(fates).collect();
    while fates
        .values()
        .any(|fate| matches!(fate, Fate::Tentative(_)))
    {
        let deleted: Vec<(Key, Side)> = work
            .iter()
            .flat_map(|key| references(&records[key]))
            .filter_map(|key| match fates.get(&key) {
                Some(Fate::Tentative(side)) if placed(key, fates, places) => Some((key, *side)),
                _ => None,
            })
            .collect();
        if deleted.is_empty() {
            return;
        }
        let before: BTreeSet<Key> = kept(fates).collect();
        keep(fates, places, deleted);
        work = kept(fates).filter(|key| !before.contains(key)).collect();
    }
}

/// The keys of the records `fates` keeps.
fn kept(fates: &BTreeMap<Key, Fate>) -> impl Iterator<Item = Key> + '_ {
    fates
        .iter()
        .filter(|(_, fate)| fate.kept())
        .map(|(key, _)| *key)
}

/// Whether the record `key` has a place, and so has each record above it that a side deleted:
/// a record that a side changed the kind of its parent may have none, and is not kept.
fn placed(key: Key, fates: &BTreeMap<Key, Fate>, places: &BTreeMap<Key, Placed>) -> bool {
    let mut at = key;
    loop {
        let Some(here) = places.get(&at) else {
            return false;
        };
        match here.place.0 {
            Parent::Key(parent) if matches!(fates.get(&parent), Some(Fate::Tentative(_))) => {
                at = parent;
            }
            _ => return true,
        }
    }
}

/// The keys that a record's own fields reference and that the reader resolves: the nodes and
/// decisions its edges and node references name. A former label names no record.
fn references(record: &Rec) -> Vec<Key> {
    let mut keys = Vec::new();
    fields_of(record, &mut keys);
    keys
}

fn fields_of(record: &Rec, keys: &mut Vec<Key>) {
    for (name, value) in &record.fields {
        if let Some((_, field)) = schema::field_of(record.kind, name) {
            value_of(value, field.shape, keys);
        }
    }
}

fn value_of(value: &Val, shape: Shape, keys: &mut Vec<Key>) {
    match (value, shape.item()) {
        (Val::List(items), _) => {
            for item in items {
                value_of(item, Shape::One(shape.item()), keys);
            }
        }
        (Val::Record(record), Item::Record(_)) => fields_of(record, keys),
        (Val::Scalar { text, .. }, item) if resolved(item) => {
            keys.extend(Key::parse(text).ok());
        }
        _ => {}
    }
}

/// Whether the reader resolves a reference of this item to a node or a decision: an edge or a
/// node reference. A decision's option, driver or successor it leaves to the validator.
const fn resolved(item: Item) -> bool {
    matches!(
        item.target(),
        Some(
            Target::Node
                | Target::Component
                | Target::Interface
                | Target::Product
                | Target::NodeOrDecision
        )
    )
}

/// Repair a reference to a record both sides deleted from the current inputs, never from
/// historical disputes on the same path. Prefer ours wherever its kind defines that field.
/// If this breaks a variant, take the conflicting fields together from a side of that kind.
fn take_ours(
    record: &mut Rec,
    base: Option<&Rec>,
    inputs: [&Rec; 2],
    gone: &impl Fn(&Key) -> bool,
) {
    let dangling: BTreeSet<_> = record
        .conflicts
        .iter()
        .filter(|conflict| names_gone(record, conflict, gone))
        .map(|conflict| conflict.field.clone())
        .collect();
    for path in &dangling {
        let Some(source) = inputs
            .into_iter()
            .find(|side| shaped_alike(record.kind, side.kind, path))
        else {
            continue;
        };
        record.set_at_path(path, source.at_path(path).cloned());
        if record.holder_of(path).is_some_and(variant_holds) {
            continue;
        }
        let Some(version) = inputs.into_iter().find(|side| side.kind == record.kind) else {
            continue;
        };
        let mut conflicts = std::mem::take(&mut record.conflicts);
        for each in &conflicts {
            if holder_path(&each.field) == holder_path(path) {
                record.set_at_path(&each.field, version.at_path(&each.field).cloned());
            }
        }
        // A conflict this merge wrote while the record held base's value is settled where both
        // sides agree with the value it holds now. One the merge carries from its inputs stays.
        let carried = carried(base, inputs[0], inputs[1]);
        conflicts.retain(|each| {
            let held = record.at_path(&each.field);
            !same(each.ours.as_ref(), held)
                || !same(each.theirs.as_ref(), held)
                || first_copy(&carried, each).is_some()
        });
        record.conflicts = conflicts;
    }
}

/// Whether the value `record` holds at the field `conflict` names references a record `gone`
/// says both sides deleted.
fn names_gone(record: &Rec, conflict: &ConflictRec, gone: &impl Fn(&Key) -> bool) -> bool {
    let Some(SideShape::Field(shape)) = side_shape(record.kind, &conflict.field) else {
        return false;
    };
    let Some(value) = record.at_path(&conflict.field) else {
        return false;
    };
    holds_gone(value, shape, gone)
}

/// Whether a field's value of `shape` references a record `gone` says both sides deleted.
fn holds_gone(value: &Val, shape: Shape, gone: &impl Fn(&Key) -> bool) -> bool {
    let mut keys = Vec::new();
    value_of(value, shape, &mut keys);
    keys.iter().any(gone)
}
