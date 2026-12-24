//! The merge by key of one file (F-32, F-33): every keyed record merged on its own, matched by
//! its key wherever each version holds it. Its own fields merge field by field, its place as one
//! value; which records survive follows from what each side did to each record; then each list
//! is merged in order over the records it holds after the merge, and the tree is built back.

use std::collections::{BTreeMap, BTreeSet};

use super::conflict::{hold, record_conflict};
use super::exist::{Fate, decide};
use super::flat::{Flat, Parent, Place, rebuild};
use super::kind::{merge_kinds, surely_kept};
use super::place::{Placed, merge_places};
use super::record::{distinct, merge_own};
use super::record_lists::Lists;
use super::references::keep_referenced;
use crate::codec::{Content, Rec};
use crate::identity::Key;

/// Merges a record file or a registry by key.
///
/// # Errors
///
/// The key of a record no place can take (see [`merge_places`]), or that the merge keeps
/// without a place or a parent.
pub(super) fn merge(
    base: Option<&Content>,
    ours: &Content,
    theirs: &Content,
) -> Result<Content, Key> {
    let sides = [
        base.map_or_else(Flat::default, Flat::of),
        Flat::of(ours),
        Flat::of(theirs),
    ];
    let merged = merge_flat(&sides, Referenced::Deleted)?;
    Ok(rebuild(merged.top, merged.records, &merged.lists))
}

/// The merge of three versions by key: the top record's own fields, every record the merge
/// keeps with its own fields and its conflicts, and every list that holds one, in merged order.
pub(super) struct ByKey {
    pub(super) top: Option<Rec>,
    pub(super) records: BTreeMap<Key, Rec>,
    pub(super) lists: BTreeMap<Place, Vec<Key>>,
}

/// What becomes of a record one side deleted and the other left as it was, while a record the
/// merge keeps references it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Referenced {
    /// Deleted, as the merge driver deletes it, leaving the reference for `loft check` to
    /// report: the driver sees one file.
    Deleted,
    /// Kept, with a conflict over `record`, as the tree merger keeps it so that its result reads.
    Kept,
}

/// Merges three versions, each by key.
///
/// # Errors
///
/// As [`merge`].
pub(super) fn merge_flat(sides: &[Flat; 3], referenced: Referenced) -> Result<ByKey, Key> {
    let [base_top, ours_top, theirs_top] = sides.each_ref().map(|side| side.top.as_ref());
    let top = ours_top
        .zip(theirs_top)
        .map(|(ours, theirs)| merge_own(base_top, ours, theirs));
    let sure = surely_kept(sides);
    let mut records = merge_records(sides, &sure);
    let kinds = records
        .iter()
        .map(|(key, record)| (*key, record.kind))
        .collect();
    let top_kind = top.as_ref().map(|top| top.kind);
    let places = merge_places(sides, &kinds, top_kind, &sure)?;
    let lists = Lists::filtered(sides, &places, top_kind);
    let mut fates = decide(sides, &places, &lists);
    let mut top = top;
    if referenced == Referenced::Kept {
        keep_referenced(top.as_mut(), &mut records, &mut fates, &places, &sides[1]);
    }
    records.retain(|key, _| fates[key].kept());
    if let Some(key) = unplaced(&records, &places) {
        return Err(key);
    }
    for (key, record) in &mut records {
        if let Fate::Despite(deleter) = fates[key] {
            let conflict = record_conflict(record, deleter);
            hold(record, conflict);
        }
        if let Some(conflict) = &places[key].conflict {
            hold(record, conflict.clone());
        }
    }
    let lists = lists.merge(&places, &mut records);
    Ok(ByKey {
        top,
        records,
        lists,
    })
}

/// A record the merge keeps without a place, or whose parent it does not keep: one the merge
/// left without a place, sure that it would delete it.
fn unplaced(records: &BTreeMap<Key, Rec>, places: &BTreeMap<Key, Placed>) -> Option<Key> {
    records.keys().copied().find(|key| match places.get(key) {
        Some(at) => match at.place.0 {
            Parent::Key(parent) => !records.contains_key(&parent),
            Parent::Top => false,
        },
        None => true,
    })
}

/// The own fields of every record a side holds, merged.
fn merge_records(sides: &[Flat; 3], sure: &BTreeSet<Key>) -> BTreeMap<Key, Rec> {
    let [_, ours, theirs] = sides;
    let keys: BTreeSet<&Key> = ours.nodes.keys().chain(theirs.nodes.keys()).collect();
    keys.into_iter()
        .map(|key| {
            let [ours, theirs] =
                [ours, theirs].map(|side| side.nodes.get(key).map(|node| &node.own));
            let record = match (ours, theirs) {
                (Some(_), Some(_)) => merge_kinds(*key, sides, sure),
                (Some(only), None) | (None, Some(only)) => Rec {
                    kind: only.kind,
                    position: only.position,
                    fields: only.fields.clone(),
                    conflicts: distinct(&only.conflicts),
                },
                (None, None) => unreachable!("a key a side holds"),
            };
            (*key, record)
        })
        .collect()
}
