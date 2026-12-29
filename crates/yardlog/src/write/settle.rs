//! Settling Yard Log after a merge, which git applies one file at a time: two records given one
//! id apart, the numbers of decisions written apart, the marks of the records the merge brought in
//! and the cycle that Build's tasks left to do record. The next command that opens Yard Log
//! settles it under its lock, as one Act.

use std::collections::BTreeMap;

use crate::actor::act::{Act, Actor, Time};
use crate::log::{Arrival, Settling, YardLog};
use crate::record::keys::{BlockKey, Handle, Key};

/// Settles Yard Log where a merge left it unsettled, and gives what the settling changed.
pub fn settle(log: &mut YardLog, at: Time, actor: Actor) -> Option<&Settling> {
    log.root.unsettled_since?;
    let act = super::act(log, at, actor);
    let renamed = rename(log);
    let renumbered = renumber(log);
    mark(log, act.revision);
    crate::assembly::advance::write_merged_into_build(log, &act);
    log.root.unsettled_since = None;
    log.root.settlings.push(Settling {
        act,
        renamed,
        renumbered,
    });
    log.root.settlings.last()
}

/// Each block in the order of its first version's Act, by key between two of one time.
fn written_order(log: &YardLog) -> Vec<(BlockKey, Handle)> {
    let mut blocks: Vec<((Time, Key), BlockKey, Handle)> = log
        .blocks()
        .map(|block| {
            let first = block.ordered()[0];
            ((first.act.at, block.key.key()), block.key, block.id.clone())
        })
        .collect();
    blocks.sort();
    blocks.into_iter().map(|(_, key, id)| (key, id)).collect()
}

/// Gives the later written of two records with one id the id with the suffix `-2`, or the
/// next number free.
fn rename(log: &mut YardLog) -> Vec<(BlockKey, Handle, Handle)> {
    let order = written_order(log);
    let mut taken: Vec<Handle> = Vec::new();
    let mut renamed = Vec::new();
    for (key, id) in order {
        if !taken.contains(&id) {
            taken.push(id);
            continue;
        }
        let new = free(log, &id, &taken);
        taken.push(new.clone());
        super::block_mut(log, key).expect("held").id = new.clone();
        let entries = log.root.stages.iter_mut();
        for entry in entries.filter(|entry| entry.key.block() == key) {
            entry.id = new.clone();
        }
        renamed.push((key, id, new));
    }
    renamed
}

/// The first of `id` with the suffix `-2`, `-3` and so on that no block holds or takes.
pub(super) fn free(log: &YardLog, id: &Handle, taken: &[Handle]) -> Handle {
    let mut n = 2;
    loop {
        let candidate = id.suffixed(n);
        if !taken.contains(&candidate) && log.find(&candidate).is_none() {
            return candidate;
        }
        n += 1;
    }
}

/// Numbers the decisions again from 1 in the order they were first written.
fn renumber(log: &mut YardLog) -> Vec<(BlockKey, u32, u32)> {
    let decisions: Vec<BlockKey> = written_order(log)
        .into_iter()
        .map(|(key, _)| key)
        .filter(|key| {
            log.block(*key)
                .is_some_and(|(_, block)| block.number.is_some())
        })
        .collect();
    let mut renumbered = Vec::new();
    let mut numbers = BTreeMap::new();
    for (number, key) in (1..).zip(decisions) {
        numbers.insert(key, number);
    }
    for (key, number) in numbers {
        let block = super::block_mut(log, key).expect("held");
        let old = block.number.replace(number).expect("a decision");
        if old != number {
            renumbered.push((key, old, number));
        }
    }
    renumbered
}

/// Marks each record the merge brought in as arrived at `revision`.
fn mark(log: &mut YardLog, revision: u64) {
    let arriving = std::mem::take(&mut log.root.arriving);
    let settle = |act: &Act, arrived: &mut Option<Arrival>| {
        if *arrived == Some(Arrival::Pending) || arriving.contains(act) {
            *arrived = Some(Arrival::At(revision));
        }
    };
    for file in &mut log.stages {
        for block in std::iter::once(&mut file.stage).chain(&mut file.blocks) {
            block
                .versions
                .iter_mut()
                .for_each(|v| settle(&v.act, &mut v.arrived));
            block
                .responses
                .iter_mut()
                .for_each(|r| settle(&r.act, &mut r.arrived));
            block
                .comments
                .iter_mut()
                .for_each(|c| settle(&c.act, &mut c.arrived));
        }
    }
    for submission in &mut log.root.submissions {
        submission
            .changes
            .iter_mut()
            .for_each(|c| settle(&c.act, &mut c.arrived));
    }
}
