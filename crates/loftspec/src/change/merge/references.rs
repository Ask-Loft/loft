//! The references the tree merger's records hold that the reader resolves (F-32): a record one
//! side deleted and the other left as it was is kept, as the other side holds it, with a
//! conflict over `record`, while a record the merge keeps references it; and a field both sides
//! changed apart, whose base value names a record both sides deleted, takes a compatible value
//! from the current inputs, preferring ours. The second runs first, before the merge places the
//! records, since it can change a record's kind; the first then runs to a fixed point, after
//! which every reference names a record the merge keeps, but one that no place can take, which
//! leaves the result unreadable. The merge driver, which sees one file, does neither.

use std::collections::{BTreeMap, BTreeSet};

use super::conflict::Side;
use super::exist::{Fate, keep};
use super::flat::{Flat, Parent};
use super::kind::{in_ours_kind, shaped_alike};
use super::place::Placed;
use super::same::same;
use crate::codec::schema::{self, Item, Shape, SideShape, Target, side_shape};
use crate::codec::{ConflictRec, Rec, Val, holder_path, variant_holds};
use crate::identity::Key;

/// Repairs each reference that a merged record holds to a record both sides deleted. Prefer ours
/// where the field's shape and the holder's variant allow it. A record that then still cannot
/// stand as its merged kind, which neither side holds it as, takes ours' kind and fields.
pub(super) fn repair_references(
    top: Option<&mut Rec>,
    records: &mut BTreeMap<Key, Rec>,
    sides: &[Flat; 3],
) {
    let [base, ours, theirs] = sides;
    let gone = |key: &Key| {
        base.nodes.contains_key(key)
            && !ours.nodes.contains_key(key)
            && !theirs.nodes.contains_key(key)
    };
    if let (Some(top), Some(left), Some(right)) = (top, &ours.top, &theirs.top) {
        take_ours(top, [left, right], &gone);
    }
    for (key, record) in records {
        let (Some(left), Some(right)) = (ours.nodes.get(key), theirs.nodes.get(key)) else {
            continue;
        };
        let inputs = [&left.own, &right.own];
        take_ours(record, inputs, &gone);
        let stands = || variant_holds(record) && !references(record).iter().any(gone);
        if inputs.iter().all(|side| side.kind != record.kind) && !stands() {
            *record = in_ours_kind(*key, sides);
        }
    }
}

/// Keeps every record a side deleted that a record the merge keeps references. Each kept record
/// is examined once, starting with the records the merge kept and following references until no
/// more records are kept.
pub(super) fn keep_referenced(
    top: Option<&Rec>,
    records: &BTreeMap<Key, Rec>,
    fates: &mut BTreeMap<Key, Fate>,
    places: &BTreeMap<Key, Placed>,
) {
    let tentative = |fates: &BTreeMap<Key, Fate>| {
        fates
            .values()
            .any(|fate| matches!(fate, Fate::Tentative(_)))
    };
    let mut referenced = top.map(references).unwrap_or_default();
    let mut work: Vec<Key> = kept(fates).collect();
    while !work.is_empty() && tentative(fates) {
        referenced.extend(work.iter().flat_map(|key| references(&records[key])));
        let deleted: Vec<(Key, Side)> = referenced
            .drain(..)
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
fn take_ours(record: &mut Rec, inputs: [&Rec; 2], gone: &impl Fn(&Key) -> bool) {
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
        let siblings: BTreeSet<_> = record
            .conflicts
            .iter()
            .filter(|each| holder_path(&each.field) == holder_path(path))
            .map(|each| each.field.clone())
            .collect();
        for sibling in &siblings {
            record.set_at_path(sibling, version.at_path(sibling).cloned());
        }
        drop_settled(record, &siblings);
    }
}

/// Drops each conflict over a field of `paths` whose sides both agree with what the record now
/// holds: one written while it held base's value, over a change that both sides made alike.
fn drop_settled(record: &mut Rec, paths: &BTreeSet<String>) {
    let mut conflicts = std::mem::take(&mut record.conflicts);
    conflicts.retain(|conflict| {
        let held = record.at_path(&conflict.field);
        let agrees = |side: &Option<Val>| same(side.as_ref(), held);
        !(paths.contains(&conflict.field) && agrees(&conflict.ours) && agrees(&conflict.theirs))
    });
    record.conflicts = conflicts;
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
    let mut keys = Vec::new();
    value_of(value, shape, &mut keys);
    keys.iter().any(gone)
}
