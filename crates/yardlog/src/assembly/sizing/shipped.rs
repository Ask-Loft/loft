//! What a shipped Assembly took (the Feature "Size the work"): its reach, as its approved spec
//! diff, the commits of its cycles and its tasks of Build give it; its days from start to merge;
//! its time at work; its cycles; and its tokens. Yard Client keeps a record of it in its home, for
//! the repository it shipped in, and history sizes later work by it.
//!
//! The parts of the code in its reach are where the files its commits changed lie, by the folders
//! that hold them: the first two segments of a file's path where it lies two folders deep or more,
//! the folder at the top of the tree where it lies directly in one, and the top of the tree for
//! every file that lies there, so that files nearly every change touches count once together. A
//! file of `spec/` or `.yard/` lies in no part.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::Time;
use crate::assembly::{answered, count, figures, gates, merge, parts};
use crate::log::{Block, YardLog};
use crate::record::assembly::Assembly;
use crate::record::body::{Body, TaskState};
use crate::record::intent::{Reach, Size};
use crate::record::keys::{Key, YardLogKey};
use crate::record::line::BUILD;
use crate::session::usage::Counts;

/// The seconds of a calendar day.
const DAY: u64 = 86_400;

/// The folders of the tree a part of the code never lies in: the specification, and Yard Log.
const NOT_CODE: [&str; 2] = ["spec/", ".yard/"];

/// The one part every file at the top of the tree lies in together: the top itself, named as no
/// folder can be, since no segment of a path git gives is empty or holds a `/`.
const TOP: &str = "/";

/// What a shipped Assembly took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shipped {
    pub key: YardLogKey,
    pub name: String,
    /// The size its intent held, where it held one.
    pub size: Option<Size>,
    pub reach: Reach,
    /// The calendar days from its start's Act to its merge, rounded up.
    pub days: u64,
    /// Its time at work, in seconds, as its cycles' figures sum it.
    pub at_work: u64,
    pub cycles: u32,
    /// Its tokens, as its sessions' totals files count them.
    pub tokens: u64,
    /// The four counts its tokens sum, by which a main Assembly's whole intent counts a shipped
    /// sub-assembly: none in a record an earlier `loft` kept.
    pub counts: Option<Counts>,
    /// Whether it is a main Assembly, whose intent splits it into sub-assemblies: history counts
    /// its sub-assemblies and not it.
    pub main: bool,
    /// The Act that started it: its first cycle's.
    pub started_at: Time,
    /// When it merged: when the forge merged it, where the record of its merge says, else when
    /// the merge was recorded; for a main Assembly shipped on its sub-assemblies' merges, when
    /// that ship was recorded.
    pub merged_at: Time,
}

/// What the Assembly whose Yard Log is `log` took, its sessions' totals files counting `counts`
/// for it: none where it is no Assembly, is dropped, or has no recorded merge, as one does that
/// reads as shipped only since its base branch holds its Yard Log, whose days are not known. A
/// main Assembly shipped on its sub-assemblies' merges counts that ship as its merge.
#[must_use]
pub fn shipped(log: &YardLog, counts: Counts) -> Option<Shipped> {
    let assembly = log.assembly()?;
    if assembly.dropped.is_some() {
        return None;
    }
    let (recorded, merged_at) = merge(assembly)?;
    let started_at = assembly.cycles_in_order().first()?.act.at;
    let intent = gates::agreed(log);
    let at_work = (figures::figures(log, recorded.at, None).iter())
        .fold(0_u64, |sum, cycle| sum.saturating_add(cycle.at_work));
    Some(Shipped {
        key: log.root.key,
        name: assembly.name.clone(),
        size: intent
            .and_then(|intent| intent.size)
            .map(|sizing| sizing.size),
        reach: reach(log, assembly),
        days: days(started_at, merged_at),
        at_work,
        cycles: count(assembly.cycles.len()),
        tokens: counts.total(),
        counts: Some(counts),
        main: intent.is_some_and(|intent| !intent.split.is_empty()),
        started_at,
        merged_at,
    })
}

/// The calendar days from `start` to `end`, rounded up: none where `end` is not later.
#[must_use]
pub const fn days(start: Time, end: Time) -> u64 {
    end.unix_seconds()
        .saturating_sub(start.unix_seconds())
        .div_ceil(DAY)
}

/// The part of the code a changed file whose path from the top of the tree is `path` lies in: the
/// first two segments of its path where it lies two folders deep or more, such as
/// `crates/loft-cli`; the folder at the top that holds it where it lies directly in one, such as
/// `schemas`; and `/`, the top of the tree, for every file that lies there. None for a file of
/// the specification or of Yard Log.
#[must_use]
pub fn part(path: &str) -> Option<&str> {
    if path.is_empty() || NOT_CODE.iter().any(|folder| path.starts_with(folder)) {
        return None;
    }
    let mut slashes = path.match_indices('/').map(|(at, _)| at);
    Some(match (slashes.next(), slashes.next()) {
        (None, _) => TOP,
        (Some(folder), None) => &path[..folder],
        (Some(_), Some(second)) => &path[..second],
    })
}

/// The reach of the Assembly whose Yard Log is `log`: the Features, Requirements and criteria its
/// approved spec diff adds, changes or removes, the parts of the code the commits of its cycles
/// changed, and the tasks of Build that were done.
fn reach(log: &YardLog, assembly: &Assembly) -> Reach {
    let report = gates::latest_pin(log)
        .and_then(|pin| gates::pinned_view(log, pin))
        .and_then(|(_, version)| parts::report(version));
    let touched = report.map(answered::touched).unwrap_or_default();
    let [features, requirements, criteria] = answered::spec_reach(&touched);
    let parts: BTreeSet<&str> = (assembly.cycles.iter())
        .filter_map(|cycle| cycle.end.as_ref())
        .flat_map(|end| &end.commits)
        .flat_map(|commit| &commit.files)
        .filter_map(|file| part(&file.path))
        .collect();
    let done_at_build = |block: &&Block| {
        matches!(&block.current().body, Body::Task(task) if task.state == TaskState::Done)
            && (log.station_of(block.key)).is_some_and(|station| station.as_str() == BUILD)
    };
    let tasks = log.blocks().filter(done_at_build).count();
    Reach {
        features,
        requirements,
        criteria: Some(criteria),
        parts: count(parts.len()),
        tasks: count(tasks),
    }
}

impl Shipped {
    /// The record Yard Client keeps in its home of what the Assembly took, shipped in the
    /// repository whose git common directory is `repository`, as JSON.
    #[must_use]
    pub fn record(&self, repository: &str) -> Vec<u8> {
        let mut record = json!({
            "key": self.key.to_string(),
            "name": self.name,
            "reach": reach_json(self.reach),
            "days": self.days,
            "atWork": self.at_work,
            "cycles": self.cycles,
            "tokens": self.tokens,
            "main": self.main,
            "repository": repository,
            "startedAt": self.started_at.to_string(),
            "mergedAt": self.merged_at.to_string(),
        });
        if let Some(size) = self.size {
            record["size"] = json!(size.as_str());
        }
        if let Some(counts) = self.counts {
            record["counts"] = counts.json();
        }
        let mut bytes = serde_json::to_vec_pretty(&record).expect("a JSON value always writes");
        bytes.push(b'\n');
        bytes
    }

    /// A record [`Shipped::record`] wrote, with the repository it names: none where it does not
    /// read as one.
    #[must_use]
    pub fn read_record(bytes: &[u8]) -> Option<(Self, String)> {
        let record: Value = serde_json::from_slice(bytes).ok()?;
        let figure = |name: &str| record[name].as_u64();
        let time = |name: &str| record[name].as_str()?.parse::<Time>().ok();
        let size = match record.get("size") {
            None => None,
            Some(size) => Some(Size::parse(size.as_str()?)?),
        };
        let shipped = Self {
            key: YardLogKey::new(Key::parse(record["key"].as_str()?).ok()?),
            name: record["name"].as_str()?.to_owned(),
            size,
            reach: read_reach(&record["reach"])?,
            days: figure("days")?,
            at_work: figure("atWork")?,
            cycles: u32::try_from(figure("cycles")?).ok()?,
            tokens: figure("tokens")?,
            counts: record.get("counts").map(Counts::from_fields),
            main: record["main"].as_bool()?,
            started_at: time("startedAt")?,
            merged_at: time("mergedAt")?,
        };
        Some((shipped, record["repository"].as_str()?.to_owned()))
    }
}

/// `reach` as JSON: its Features, Requirements, criteria where it holds them, parts and tasks.
#[must_use]
pub fn reach_json(reach: Reach) -> Value {
    let mut given = json!({
        "features": reach.features,
        "requirements": reach.requirements,
        "parts": reach.parts,
        "tasks": reach.tasks,
    });
    if let Some(criteria) = reach.criteria {
        given["criteria"] = json!(criteria);
    }
    given
}

/// A reach [`reach_json`] wrote, whose criteria a record an earlier `loft` kept leaves out.
fn read_reach(reach: &Value) -> Option<Reach> {
    let figure = |name: &str| u32::try_from(reach[name].as_u64()?).ok();
    let criteria = match reach.get("criteria") {
        None => None,
        Some(_) => Some(figure("criteria")?),
    };
    Some(Reach {
        features: figure("features")?,
        requirements: figure("requirements")?,
        criteria,
        parts: figure("parts")?,
        tasks: figure("tasks")?,
    })
}
