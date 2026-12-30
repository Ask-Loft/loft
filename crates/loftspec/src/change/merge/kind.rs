//! A keyed record's own fields where its versions differ in kind (F-32). The kind merges as one
//! value: the side that changed it wins, base where the sides changed it apart, and ours where
//! base lacks the record; a kind that cannot hold a record the merge surely keeps beneath it
//! gives way to another version's kind that can. Each version is then read as that kind, keeping
//! the fields that kind defines as the version's own kind does and base's value of every other
//! field, and the record merges field by field as if it had kept its kind. Where it then forms
//! no variant without a reference to a record both sides deleted, the tree merger takes ours'
//! kind and fields instead ([`in_ours_kind`]). A record that is not of a kind to which a side
//! changed it gains a conflict over its kind.

use std::collections::{BTreeMap, BTreeSet};

use super::conflict::{hold, kind_conflict};
use super::flat::{Flat, Parent, holds_list};
use super::record::{keep_ours, merge_own};
use crate::codec::Rec;
use crate::codec::schema::{Kind, side_shape};
use crate::identity::Key;

/// The own fields of each version of the record keyed `key`: base's where it holds the record,
/// and ours' and theirs', which both hold it.
fn versions(key: Key, sides: &[Flat; 3]) -> (Option<&Rec>, &Rec, &Rec) {
    let [base, ours, theirs] = sides
        .each_ref()
        .map(|side| side.nodes.get(&key).map(|node| &node.own));
    let (ours, theirs) = ours
        .zip(theirs)
        .expect("a record ours and theirs both hold");
    (base, ours, theirs)
}

/// Merges the own fields of the record keyed `key`, which ours and theirs both hold.
pub(super) fn merge_kinds(key: Key, sides: &[Flat; 3], sure: &BTreeSet<Key>) -> Rec {
    let (base, ours, theirs) = versions(key, sides);
    if ours.kind == theirs.kind && base.is_none_or(|base| base.kind == ours.kind) {
        // Every version is of the merged kind, and reads as that kind as it is.
        return merge_own(base, ours, theirs);
    }
    let kind = merged_kind(key, sides, sure);
    let before = base.map(|base| as_kind(base, kind, None));
    let read = |version: &Rec| as_kind(version, kind, before.as_ref());
    let record = merge_own(before.as_ref(), &read(ours), &read(theirs));
    with_kinds(record, base, ours, theirs)
}

/// `record`, merged from the three versions, with a conflict over its kind where it lacks a
/// side's change of it.
fn with_kinds(mut record: Rec, base: Option<&Rec>, ours: &Rec, theirs: &Rec) -> Rec {
    if let Some(conflict) = kind_conflict(&record, base, ours, theirs) {
        hold(&mut record, conflict);
    }
    record
}

/// The record keyed `key` as ours holds it, in kind and fields, with a conflict over each field
/// to which theirs does not give the same value, and over the kind: for a record that cannot
/// stand as its merged kind, where neither side is of that kind. Theirs is read without base's
/// values, so that a field its kind lacks is a difference.
pub(super) fn in_ours_kind(key: Key, sides: &[Flat; 3]) -> Rec {
    let (base, ours, theirs) = versions(key, sides);
    let read = |version: &Rec| as_kind(version, ours.kind, None);
    let record = keep_ours(base.map(read).as_ref(), ours, &read(theirs));
    with_kinds(record, base, ours, theirs)
}

/// The record's kind in the result. A kind that lacks a list in which a side holds a record
/// beneath it that the merge surely keeps gives way to the next version's that has every such
/// list; a record the merge deletes needs no list.
fn merged_kind(key: Key, sides: &[Flat; 3], sure: &BTreeSet<Key>) -> Kind {
    let (base, ours, theirs) = versions(key, sides);
    let versions = match base {
        _ if ours.kind == theirs.kind => [
            ours.kind,
            theirs.kind,
            base.map_or(ours.kind, |base| base.kind),
        ],
        Some(base) if base.kind == ours.kind => [theirs.kind, ours.kind, base.kind],
        Some(base) if base.kind == theirs.kind => [ours.kind, theirs.kind, base.kind],
        Some(base) => [base.kind, ours.kind, theirs.kind],
        None => [ours.kind, theirs.kind, ours.kind],
    };
    let beneath: BTreeSet<&str> = children(key, sides)
        .filter(|(_, child)| sure.contains(child))
        .map(|(name, _)| name)
        .collect();
    let holds = |kind: &Kind| beneath.iter().all(|name| holds_list(*kind, name));
    versions.into_iter().find(holds).unwrap_or(versions[0])
}

/// Each record a side holds directly beneath the record keyed `key`, with the list it is in.
fn children(key: Key, sides: &[Flat; 3]) -> impl Iterator<Item = (&'static str, Key)> + '_ {
    sides[1..]
        .iter()
        .flat_map(move |side| {
            side.lists
                .range((Parent::Key(key), "")..)
                .take_while(move |((parent, _), _)| *parent == Parent::Key(key))
        })
        .flat_map(|((_, name), keys)| keys.iter().map(|child| (*name, *child)))
}

/// The keys of the records the merge keeps whatever becomes of their places: those both sides
/// hold or base lacks, those the one side that holds them changed in their own fields or their
/// place, and those that hold such a record beneath them.
pub(super) fn surely_kept(sides: &[Flat; 3]) -> BTreeSet<Key> {
    let mut known = BTreeMap::new();
    let keys = sides[1..]
        .iter()
        .flat_map(|side| side.nodes.keys().copied());
    keys.filter(|key| kept(*key, sides, &mut known)).collect()
}

/// Whether the merge surely keeps the record keyed `key`; `known` holds each answer found so
/// far.
fn kept(key: Key, sides: &[Flat; 3], known: &mut BTreeMap<Key, bool>) -> bool {
    if let Some(kept) = known.get(&key) {
        return *kept;
    }
    // A record met again on its way down, through moves that nest records apart, adds nothing.
    known.insert(key, false);
    let [base, ours, theirs] = sides.each_ref().map(|side| side.nodes.get(&key));
    let kept = match (base, ours, theirs) {
        (None, ..) | (Some(_), Some(_), Some(_)) => true,
        (Some(_), None, None) => false,
        (Some(base), Some(kept), None) | (Some(base), None, Some(kept)) => kept.changed_from(base),
    } || children(key, sides).any(|(_, child)| kept(child, sides, known));
    known.insert(key, kept);
    kept
}

/// Whether a field or conflict path takes the same shape in both kinds.
pub(super) fn shaped_alike(kind: Kind, other: Kind, path: &str) -> bool {
    let shape = side_shape(kind, path);
    shape.is_some() && shape == side_shape(other, path)
}

/// `record` read as a record of `kind`: the fields, and the conflicts, whose values `kind`
/// shapes as the record's own kind does, and base's value of each field the record's kind does
/// not define so; a side that changed the kind has not deleted such a field.
fn as_kind(record: &Rec, kind: Kind, base: Option<&Rec>) -> Rec {
    let alike = |path: &str| shaped_alike(kind, record.kind, path);
    let mut read = Rec {
        kind,
        position: record.position,
        fields: record
            .fields
            .iter()
            .filter(|(name, _)| alike(name))
            .cloned()
            .collect(),
        conflicts: record
            .conflicts
            .iter()
            .filter(|conflict| alike(&conflict.field))
            .cloned()
            .collect(),
    };
    for (name, value) in base.map_or(&[][..], |base| &base.fields[..]) {
        if !alike(name) {
            read.set(name, value.clone());
        }
    }
    read
}
