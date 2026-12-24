//! The merge of one record over its fields (F-32): a field one side changed takes the
//! change, a field both changed alike takes it once, and a field both changed apart keeps its
//! base value and gains a conflict on the record that holds it (RQ-120..RQ-122). An unkeyed
//! record inside it merges field by field under a dotted path.

use super::conflict::{Host, hold};
use super::list::merge_list;
use super::same::{first_copy, same, same_conflict};
use super::three_way;
use crate::codec::schema::{self, Field, Item, Shape};
use crate::codec::{ConflictRec, Rec, Val, variant_holds};

/// One field's value on each side, and whether base has the record at all.
struct Sides<'a> {
    base: Option<&'a Val>,
    ours: Option<&'a Val>,
    theirs: Option<&'a Val>,
    base_record: bool,
}

/// Merges a record that holds conflicts over its own fields, with no list of keyed records in
/// it: its fields, then the conflicts already on it, merged as a set, followed by those the
/// merge writes.
pub(super) fn merge_own(base: Option<&Rec>, ours: &Rec, theirs: &Rec) -> Rec {
    // Variant fallback can discard tentative conflicts. Update carried copies only afterward.
    let mut found = Vec::new();
    let mut record = merge_fields(base, ours, theirs, &mut Host::root(&mut found));
    record.conflicts = carried(base, ours, theirs);
    for conflict in found {
        hold(&mut record, conflict);
    }
    record
}

/// The conflicts the inputs already hold: one on both sides, or twice on one, is written once,
/// one that a side removed is removed, and one that a side added is added.
fn carried(base: Option<&Rec>, ours: &Rec, theirs: &Rec) -> Vec<ConflictRec> {
    let original = |conflict: &ConflictRec| base.and_then(|b| first_copy(&b.conflicts, conflict));
    let kept = ours.conflicts.iter().filter_map(|left| {
        let Some(before) = original(left) else {
            return Some(left);
        };
        // Removal wins. If both kept the dispute, either side can have swapped it.
        let right = first_copy(&theirs.conflicts, left)?;
        Some(if same_conflict(left, before) {
            right
        } else {
            left
        })
    });
    let added = theirs
        .conflicts
        .iter()
        .filter(|right| original(right).is_none());
    distinct(kept.chain(added))
}

/// A record taken from one input still carries each dispute only once.
pub(super) fn from_one(record: &Rec) -> Rec {
    Rec {
        kind: record.kind,
        position: record.position,
        fields: record.fields.clone(),
        conflicts: distinct(&record.conflicts),
    }
}

/// Keep the first copy in input order.
fn distinct<'a>(conflicts: impl IntoIterator<Item = &'a ConflictRec>) -> Vec<ConflictRec> {
    let mut carried = Vec::new();
    for conflict in conflicts {
        if first_copy(&carried, conflict).is_none() {
            carried.push(conflict.clone());
        }
    }
    carried
}

/// Merges the fields of one record; its conflicts go to `host`. A record whose merged fields
/// form none of its variants keeps its base and conflicts on each field either side changed.
fn merge_fields(base: Option<&Rec>, ours: &Rec, theirs: &Rec, host: &mut Host<'_>) -> Rec {
    let kind = ours.kind;
    let mark = host.conflicts.len();
    let mut record = Rec::new(kind);
    for each in schema::fields_of(kind) {
        let sides = sides(each, base, ours, theirs);
        if let Some(value) = merge_field(each, &sides, host) {
            record.set(each.name, value);
        }
    }
    if variant_holds(&record) {
        return record;
    }
    host.conflicts.truncate(mark);
    // `merge_own` sets the record's own conflicts; an unkeyed record holds none.
    let record = base.unwrap_or(ours).clone();
    for each in schema::fields_of(kind) {
        let sides = sides(each, base, ours, theirs);
        if !same(sides.ours, sides.base) || !same(sides.theirs, sides.base) {
            host.conflict(each.name, [sides.base, sides.ours, sides.theirs]);
        }
    }
    record
}

fn sides<'a>(each: &Field, base: Option<&'a Rec>, ours: &'a Rec, theirs: &'a Rec) -> Sides<'a> {
    Sides {
        base: base.and_then(|record| record.get(each.name)),
        ours: ours.get(each.name),
        theirs: theirs.get(each.name),
        base_record: base.is_some(),
    }
}

fn merge_field(each: &Field, sides: &Sides<'_>, host: &mut Host<'_>) -> Option<Val> {
    let alike = |left: &_, right: &_| same(*left, *right);
    if let Some(kept) = three_way(&sides.base, sides.ours, sides.theirs, alike) {
        return kept.cloned();
    }
    match (each.shape, sides.base, sides.ours, sides.theirs) {
        (Shape::List(_), base, ours, theirs) => Some(Val::List(merge_list(
            each,
            [list(base), list(ours), list(theirs)],
            host,
        ))),
        (Shape::One(Item::Record(_)), base, Some(Val::Record(ours)), Some(Val::Record(theirs))) => {
            // A sub-record base lacks merges as one both sides added (S7).
            let base = match base {
                Some(Val::Record(base)) => Some(base),
                _ => None,
            };
            Some(Val::Record(merge_fields(
                base,
                ours,
                theirs,
                &mut host.nest(each.name),
            )))
        }
        _ => {
            host.conflict(each.name, [sides.base, sides.ours, sides.theirs]);
            if sides.base_record {
                sides.base.cloned()
            } else {
                sides.ours.cloned()
            }
        }
    }
}

fn list(value: Option<&Val>) -> &[Val] {
    match value {
        Some(Val::List(items)) => items,
        _ => &[],
    }
}
