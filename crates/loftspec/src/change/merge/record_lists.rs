//! The lists of one file across the three versions: each filtered to the records the merge
//! places in it, the order each keeps, the records each side moved, and each merged in order
//! over the records that survive.

use std::collections::{BTreeMap, BTreeSet};

use super::conflict::{Side, hold, position_conflict};
use super::flat::{Flat, Parent, Place, order_of};
use super::order::{merge_order, moved};
use super::place::Placed;
use crate::codec::Rec;
use crate::codec::schema::{Kind, Order};
use crate::identity::Key;

/// Each version's lists, each filtered to the records the merge places in it and those no side
/// holds, so that a record moved elsewhere makes no neighbor look moved; the order each list
/// keeps; and the records ours and theirs each moved within each list in authored order.
pub(super) struct Lists {
    sides: [BTreeMap<Place, Vec<Key>>; 3],
    orders: BTreeMap<Place, Order>,
    moved: [BTreeMap<Place, BTreeSet<Key>>; 2],
}

impl Lists {
    pub(super) fn filtered(
        sides: &[Flat; 3],
        places: &BTreeMap<Key, Placed>,
        top: Option<Kind>,
    ) -> Self {
        let mut orders = BTreeMap::new();
        let filtered = sides.each_ref().map(|side| {
            let mut lists = BTreeMap::new();
            for (place, keys) in &side.lists {
                let parent = match place.0 {
                    Parent::Top => top,
                    Parent::Key(parent) => side.nodes.get(&parent).map(|node| node.own.kind),
                };
                orders
                    .entry(*place)
                    .or_insert_with(|| order_of(parent, place.1));
                let here =
                    |key: &&Key| places.get(*key).is_none_or(|placed| placed.place == *place);
                lists.insert(*place, keys.iter().filter(here).copied().collect());
            }
            lists
        });
        let mut lists = Self {
            sides: filtered,
            orders,
            moved: Default::default(),
        };
        lists.moved = [1, 2].map(|side| lists.moved_in(side));
        lists
    }

    /// The records `side` holds elsewhere than base does in each list in authored order.
    fn moved_in(&self, side: usize) -> BTreeMap<Place, BTreeSet<Key>> {
        self.orders
            .keys()
            .filter(|place| self.authored(place))
            .map(|place| (*place, moved(self.list(0, place), self.list(side, place))))
            .collect()
    }

    fn list(&self, side: usize, place: &Place) -> &[Key] {
        self.sides[side].get(place).map_or(&[], Vec::as_slice)
    }

    fn authored(&self, place: &Place) -> bool {
        self.orders.get(place) == Some(&Order::Authored)
    }

    /// Whether `side` holds `key` elsewhere in the list `place` than base does, in a list in
    /// authored order.
    pub(super) fn moved(&self, side: Side, place: &Place, key: Key) -> bool {
        let side = match side {
            Side::Ours => 0,
            Side::Theirs => 1,
        };
        self.moved[side]
            .get(place)
            .is_some_and(|moved| moved.contains(&key))
    }

    /// Every list that holds a record after the merge, in merged order; a record both sides
    /// moved apart within its list gains a conflict over `position` (RQ-124).
    pub(super) fn merge(
        &self,
        places: &BTreeMap<Key, Placed>,
        records: &mut BTreeMap<Key, Rec>,
    ) -> BTreeMap<Place, Vec<Key>> {
        let targets: BTreeSet<Place> = records.keys().map(|key| places[key].place).collect();
        targets
            .into_iter()
            .map(|place| (place, self.merge_list(place, records)))
            .collect()
    }

    fn merge_list(&self, place: Place, records: &mut BTreeMap<Key, Rec>) -> Vec<Key> {
        let [base, ours, theirs] = [0, 1, 2].map(|side| self.list(side, &place));
        // Each record the merge keeps has a place (`unplaced`), and each list holds only the
        // records placed in it (`Lists::filtered`): a record here survives if it is kept.
        let kept: &BTreeMap<Key, Rec> = records;
        let survives = |key: &Key| kept.contains_key(key);
        if !self.authored(&place) {
            // The writer sorts the list; which records it holds is all the merge settles.
            let mut seen = BTreeSet::new();
            return ours
                .iter()
                .chain(theirs)
                .chain(base)
                .filter(|key| survives(key) && seen.insert(**key))
                .copied()
                .collect();
        }
        let merged = merge_order(base, ours, theirs, &survives);
        for position in &merged.conflicts {
            if let Some(record) = records.get_mut(&position.element) {
                hold(record, position_conflict(position));
            }
        }
        merged.order
    }
}
