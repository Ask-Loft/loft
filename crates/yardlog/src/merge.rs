//! The merge of two copies of one file of Yard Log, as git's merge driver runs it: records join
//! by key, every version and every answer of either copy is kept, and what this copy did not
//! hold is marked as arriving. What spans files, ids shared by two records and the numbers of
//! decisions written apart, is left to the settling of the next command.

use std::collections::HashSet;

use crate::actor::act::Act;
use crate::assembly::labels;
use crate::codec::labels::{LABELS, read_labels, write_labels};
use crate::codec::{FileError, ROOT, ReadError, position, session};
use crate::log::{Arrival, Block, Change, Parent, Root, Run, StageFile, Submission};
use crate::record::assembly::{Assembly, Merged};
use crate::write::ship::{MergeSource, source};

/// Joins `theirs` into `ours`, this copy, over their common `base` where there is one.
#[must_use]
pub fn merge_root(base: Option<&Root>, ours: &Root, theirs: &Root) -> Root {
    let (first, other) = if (theirs.opened.at, theirs.key) < (ours.opened.at, ours.key) {
        (theirs, ours)
    } else {
        (ours, theirs)
    };
    let mut merged = ours.merged.clone();
    for key in theirs
        .merged
        .iter()
        .chain(std::iter::once(&other.key).filter(|key| **key != first.key))
    {
        if !merged.contains(key) {
            merged.push(*key);
        }
    }
    let closed = [&ours.closed, &theirs.closed]
        .into_iter()
        .flatten()
        .min_by_key(|act| (act.at, act.revision))
        .cloned();
    // Every Act of either copy, held in each root since Yard Log was opened: looked up by hash.
    let held: HashSet<&Act> = ours.acts.iter().collect();
    let new: Vec<Act> = theirs
        .acts
        .iter()
        .filter(|act| !held.contains(act))
        .cloned()
        .collect();
    let mut acts = ours.acts.clone();
    acts.extend(new.iter().cloned());
    let arrived: HashSet<&Act> = ours.arriving.iter().collect();
    let mut arriving = ours.arriving.clone();
    arriving.extend(new.into_iter().filter(|act| !arrived.contains(act)));
    let mut settlings = ours.settlings.clone();
    settlings.extend(
        theirs
            .settlings
            .iter()
            .filter(|s| !ours.settlings.contains(s))
            .cloned(),
    );
    Root {
        format: ours.format.max(theirs.format),
        key: first.key,
        branch: ours.branch.clone(),
        base: first.base.clone(),
        opened_as: ours.opened_as.clone(),
        parent: join_parent(ours, theirs, first),
        title: ours.title.clone(),
        revision: ours.revision.max(theirs.revision) + 1,
        opened: first.opened.clone(),
        stages: ordered(
            base.map(|root| root.stages.as_slice()),
            &ours.stages,
            &theirs.stages,
            |entry| entry.key,
        ),
        submissions: join(
            &ours.submissions,
            &theirs.submissions,
            |s| s.key,
            join_submission,
        ),
        merged,
        closed,
        acts,
        unsettled_since: Some(
            ours.unsettled_since
                .map_or(ours.revision, |since| since.min(ours.revision)),
        ),
        arriving,
        settlings,
        assembly: if ours.key == theirs.key {
            join_assembly(ours.assembly.as_deref(), theirs.assembly.as_deref())
        } else {
            first.assembly.clone()
        },
    }
}

/// The parent two roots name: of two copies of one Yard Log, the one either names, `ours` first,
/// since a write may name the parent of an open Yard Log in one copy alone; of two Yard Logs opened
/// apart, that of `first`, the earlier opened.
fn join_parent(ours: &Root, theirs: &Root, first: &Root) -> Option<Parent> {
    if ours.key == theirs.key {
        ours.parent.or(theirs.parent)
    } else {
        first.parent
    }
}

/// Joins two copies of one Assembly's section: every cycle, pause, return, pin and record of
/// its pull request that either holds is kept once, by its key, in the order of its Act, and
/// the earlier drop and merge.
fn join_assembly(ours: Option<&Assembly>, theirs: Option<&Assembly>) -> Option<Box<Assembly>> {
    let (ours, theirs) = match (ours, theirs) {
        (Some(ours), Some(theirs)) => (ours, theirs),
        (one, other) => return one.or(other).cloned().map(Box::new),
    };
    let mut cycles = union(&ours.cycles, &theirs.cycles, |c| c.key, |c| &c.act);
    for cycle in &mut cycles {
        if cycle.end.is_none() {
            cycle.end = theirs
                .cycles
                .iter()
                .chain(&ours.cycles)
                .find(|other| other.key == cycle.key && other.end.is_some())
                .and_then(|other| other.end.clone());
        }
    }
    let mut pauses = union(&ours.pauses, &theirs.pauses, |p| p.key, |p| &p.deed.act);
    for pause in &mut pauses {
        if pause.resumed.is_none() {
            pause.resumed = theirs
                .pauses
                .iter()
                .find(|other| other.key == pause.key)
                .and_then(|other| other.resumed.clone());
        }
    }
    let mut pins = ours.pins.clone();
    pins.extend(
        theirs
            .pins
            .iter()
            .filter(|p| !ours.pins.contains(p))
            .cloned(),
    );
    pins.sort_by_key(|pin| (pin.act.at, pin.act.revision));
    Some(Box::new(Assembly {
        cycles,
        pauses,
        returns: union(&ours.returns, &theirs.returns, |r| r.key, |r| &r.deed.act),
        pins,
        pulls: union(&ours.pulls, &theirs.pulls, |p| p.key, |p| &p.act),
        dropped: [&ours.dropped, &theirs.dropped]
            .into_iter()
            .flatten()
            .min_by_key(|d| (d.act.at, d.act.revision))
            .cloned(),
        merged: join_merged(ours, theirs),
        ..ours.clone()
    }))
}

/// The merge kept of two copies of an Assembly: the earlier by its Act. Where a copy records a pull
/// request as merged, the forge gave its merge, whose commit is kept, as in one Yard Log it takes
/// the place of the base branch's, with the earlier of the times the copies give.
fn join_merged(ours: &Assembly, theirs: &Assembly) -> Option<Merged> {
    let mut held: Vec<(MergeSource, &Merged)> = [ours, theirs]
        .into_iter()
        .filter_map(|copy| Some((source(copy), copy.merged.as_ref()?)))
        .collect();
    held.sort_by_key(|(_, merged)| (merged.act.at, merged.act.revision));
    let mut kept = held.first()?.1.clone();
    if let Some((_, forge)) = (held.iter()).find(|(source, _)| *source == MergeSource::Forge) {
        kept.commit.clone_from(&forge.commit);
        kept.at = held.iter().filter_map(|(_, merged)| merged.at).min();
    }
    Some(kept)
}

/// The records of both copies, each once by its key, in the order of its Act.
fn union<T: Clone, K: PartialEq + Ord + Copy>(
    ours: &[T],
    theirs: &[T],
    key: impl Fn(&T) -> K,
    act: impl Fn(&T) -> &crate::Act,
) -> Vec<T> {
    let mut result: Vec<T> = ours.to_vec();
    for item in theirs {
        if !result.iter().any(|other| key(other) == key(item)) {
            result.push(item.clone());
        }
    }
    result.sort_by_key(|item| (act(item).at, act(item).revision, key(item)));
    result
}

/// Joins `theirs` into `ours`, two copies of one stage's file.
#[must_use]
pub fn merge_stage(base: Option<&StageFile>, ours: &StageFile, theirs: &StageFile) -> StageFile {
    let blocks = join(&ours.blocks, &theirs.blocks, |b| b.key, join_block);
    let order = ordered(
        base.map(|file| file.blocks.as_slice()),
        &ours.blocks,
        &theirs.blocks,
        |block| block.key,
    );
    StageFile {
        stage: join_block(&ours.stage, &theirs.stage),
        blocks: order
            .into_iter()
            .map(|block| {
                blocks
                    .iter()
                    .find(|b| b.key == block.key)
                    .expect("joined")
                    .clone()
            })
            .collect(),
        runs: join_runs(&ours.runs, &theirs.runs),
    }
}

/// The runs of both copies, each once by its key, with its end and summary where either holds
/// them.
fn join_runs(ours: &[Run], theirs: &[Run]) -> Vec<Run> {
    let mut runs = union(ours, theirs, |run| run.key, |run| &run.act);
    for run in &mut runs {
        let other = theirs
            .iter()
            .chain(ours)
            .filter(|other| other.key == run.key);
        for other in other {
            if run.end.is_none() {
                run.end.clone_from(&other.end);
            }
            if run.summary.is_none() {
                run.summary.clone_from(&other.summary);
            }
        }
    }
    runs
}

/// The base's records in its order, then each copy's new records in their order within it.
fn ordered<T: Clone, K: PartialEq>(
    base: Option<&[T]>,
    ours: &[T],
    theirs: &[T],
    key: impl Fn(&T) -> K,
) -> Vec<T> {
    let mut result: Vec<T> = Vec::new();
    let has = |result: &[T], item: &T| result.iter().any(|other| key(other) == key(item));
    let present = |item: &&T| {
        ours.iter()
            .chain(theirs)
            .any(|other| key(other) == key(item))
    };
    for item in base.unwrap_or_default().iter().filter(present) {
        let current = ours
            .iter()
            .chain(theirs)
            .find(|other| key(other) == key(item))
            .expect("present");
        result.push(current.clone());
    }
    for item in ours.iter().chain(theirs) {
        if !has(&result, item) {
            result.push(item.clone());
        }
    }
    result
}

/// The records of both, each record both hold joined, in `ours`' order then `theirs`' new
/// ones, which arrive.
fn join<T: Clone + Arrive, K: PartialEq>(
    ours: &[T],
    theirs: &[T],
    key: impl Fn(&T) -> K,
    both: impl Fn(&T, &T) -> T,
) -> Vec<T> {
    let mut result: Vec<T> = ours
        .iter()
        .map(
            |item| match theirs.iter().find(|other| key(other) == key(item)) {
                Some(other) => both(item, other),
                None => item.clone(),
            },
        )
        .collect();
    for item in theirs {
        if !ours.iter().any(|other| key(other) == key(item)) {
            let mut arriving = item.clone();
            arriving.arrive();
            result.push(arriving);
        }
    }
    result
}

fn join_block(ours: &Block, theirs: &Block) -> Block {
    let mut block = ours.clone();
    for version in &theirs.versions {
        if !block.versions.iter().any(|v| v.key == version.key) {
            let mut arriving = version.clone();
            arriving.arrived = Some(Arrival::Pending);
            block.versions.push(arriving);
        }
    }
    for response in &theirs.responses {
        if !block.responses.iter().any(|r| r.key == response.key) {
            let mut arriving = response.clone();
            arriving.arrived = Some(Arrival::Pending);
            block.responses.push(arriving);
        }
    }
    block
}

fn join_submission(ours: &Submission, theirs: &Submission) -> Submission {
    let mut submission = ours.clone();
    for change in &theirs.changes {
        let same = |other: &Change| other.what == change.what && other.act == change.act;
        if !submission.changes.iter().any(same) {
            submission.changes.push(Change {
                arrived: Some(Arrival::Pending),
                ..change.clone()
            });
        }
    }
    submission
}

/// A record that a merge brings into this copy, with all it holds.
trait Arrive {
    fn arrive(&mut self);
}

impl Arrive for Block {
    fn arrive(&mut self) {
        for version in &mut self.versions {
            version.arrived = Some(Arrival::Pending);
        }
        for response in &mut self.responses {
            response.arrived = Some(Arrival::Pending);
        }
    }
}

impl Arrive for Submission {
    fn arrive(&mut self) {
        for change in &mut self.changes {
            change.arrived = Some(Arrival::Pending);
        }
    }
}

/// Which of two copies of a session's file a merge takes whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Ours,
    Theirs,
}

/// Takes one of two copies of a file one session writes alone, its tokens or its activity,
/// named as in Yard Log's folder: `theirs` where its last event ended later, else `ours`.
///
/// # Errors
///
/// A copy is not a mapping, or names its last event's end other than as a time.
pub fn take_session_file(
    name: &str,
    ours: &[u8],
    theirs: &[u8],
) -> Result<Taken, (&'static str, FileError)> {
    let ours = session::last_ended(name, ours).map_err(|error| ("ours", error))?;
    let theirs = session::last_ended(name, theirs).map_err(|error| ("theirs", error))?;
    Ok(later(&ours, &theirs))
}

/// Takes one of two copies of the branch's position, `git.yaml`: `theirs` where it was saved
/// later, else `ours`.
///
/// # Errors
///
/// A copy does not read, or names a format other than the one this `loft` writes.
pub fn take_position_file(ours: &[u8], theirs: &[u8]) -> Result<Taken, (&'static str, FileError)> {
    let ours = position::saved_at(ours).map_err(|error| ("ours", error))?;
    let theirs = position::saved_at(theirs).map_err(|error| ("theirs", error))?;
    Ok(later(&ours, &theirs))
}

/// `theirs` where it is the later, else `ours`: of two of one time, this copy.
fn later<T: Ord>(ours: &T, theirs: &T) -> Taken {
    if theirs > ours {
        Taken::Theirs
    } else {
        Taken::Ours
    }
}

/// Merges two copies of one file of Yard Log, named as in its folder, over their base, and
/// gives the text of the result: the root and a stage's file joined by key, `git.yaml` taken
/// whole from the copy saved later, and two copies of a labels file joined where they agree,
/// whatever their base held.
///
/// # Errors
///
/// A copy does not read as `yardlog`, or as `yardlabels`; a `git.yaml` names a format other than
/// the one this `loft` writes; or the two copies of a labels file disagree, as `both`.
pub fn merge_file(
    name: &str,
    base: Option<&[u8]>,
    ours: &[u8],
    theirs: &[u8],
) -> Result<String, (&'static str, FileError)> {
    if name == position::FILE {
        let taken = match take_position_file(ours, theirs)? {
            Taken::Ours => ours,
            Taken::Theirs => theirs,
        };
        // A copy that reads is text.
        return Ok(String::from_utf8_lossy(taken).into_owned());
    }
    if name == LABELS {
        let read = |which, bytes: &[u8]| read_labels(bytes).map_err(|e| (which, e));
        let joined = labels::join(&read("ours", ours)?, &read("theirs", theirs)?);
        let disagree = |message| FileError {
            file: LABELS.to_owned(),
            error: ReadError {
                position: None,
                message,
            },
        };
        return joined
            .map(|joined| write_labels(&joined))
            .map_err(|message| ("both", disagree(message)));
    }
    if name == ROOT {
        let read = |which, bytes: &[u8]| crate::codec::read_root(bytes).map_err(|e| (which, e));
        let base = base.map(|bytes| read("base", bytes)).transpose()?;
        let merged = merge_root(
            base.as_ref(),
            &read("ours", ours)?,
            &read("theirs", theirs)?,
        );
        return Ok(crate::codec::write_root(&merged));
    }
    let read = |which, bytes: &[u8]| crate::codec::read_stage(name, bytes).map_err(|e| (which, e));
    let base = base.map(|bytes| read("base", bytes)).transpose()?;
    let merged = merge_stage(
        base.as_ref(),
        &read("ours", ours)?,
        &read("theirs", theirs)?,
    );
    Ok(crate::codec::write_stage(&merged))
}
