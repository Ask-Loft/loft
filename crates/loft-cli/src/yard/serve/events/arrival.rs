//! Where each event of a batch is kept: its agent's working tree, that tree's open Yard Log, the
//! stage the event counts toward, the submissions open as it arrives and where it lies on an
//! Assembly's line, each worked out once for the batch.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;
use yardlog::assembly::placement;
use yardlog::session::placed::Placed;
use yardlog::session::totals::Toward;
use yardlog::{YardLog, query, stages};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::{Held, Place, YardStore};

use crate::yard::session::event::{Event, Who, agent_of};
use crate::yard::working_tree;

/// Where an event is kept: its agent's tree and branch, the stage it counts toward, the
/// submissions open as it arrives, and where it lies on an Assembly's line.
pub(super) struct Arrival {
    pub(super) store: YardStore,
    pub(super) stage: Option<String>,
    pub(super) open: Vec<String>,
    pub(super) placed: Option<Placed>,
}

impl Arrival {
    pub(super) fn toward(&self) -> Toward<'_> {
        Toward {
            stage: self.stage.as_deref(),
            open: &self.open,
            placed: self.placed.as_ref(),
        }
    }
}

/// What the stage an event counts toward depends on: its directory's Yard Log, its agent,
/// whether a subagent's run starts, and the task it names, if any, where that is text. A batch
/// works out each one's stage once.
#[derive(PartialEq, Eq, Hash)]
struct StageQuery<'a> {
    dir: &'a str,
    host: &'a str,
    session: &'a str,
    who: &'a Who,
    starting: bool,
    task: Named<'a>,
}

/// The task an event names.
#[derive(PartialEq, Eq, Hash)]
enum Named<'a> {
    None,
    Task(&'a str),
    /// A `task` that is not text, which names no block.
    Unusable,
}

impl<'a> StageQuery<'a> {
    /// The query of `event`, whose agent's working tree is the directory `dir`.
    fn of(event: &'a Event, dir: &'a str) -> Self {
        Self {
            dir,
            host: &event.host,
            session: &event.session,
            who: &event.who,
            starting: matches!(event.who, Who::Sub { .. }) && event.kind == "subagent.start",
            task: match event.posted.get("task").map(Value::as_str) {
                None => Named::None,
                Some(Some(id)) => Named::Task(id),
                Some(None) => Named::Unusable,
            },
        }
    }

    /// The stage counted, by its key: the agent's working stage, or, as a subagent's run
    /// starts, the stage that run starts in. A posted task that is not text counts toward none.
    /// Where the stage lies in an Assembly's Yard Log, also where the event lies on its line.
    fn place(&self, log: &YardLog) -> (Option<String>, Option<Placed>) {
        let agent = agent_of(self.host, self.session, self.who);
        let task = match self.task {
            Named::None => None,
            Named::Task(id) => Some(id),
            Named::Unusable => return (None, None),
        };
        let stage = if self.starting {
            stages::starting_stage(log, &agent, task)
        } else {
            stages::working_stage(log, &agent, task)
        };
        let placed = stage.and_then(|_| placement::place(log, &agent));
        (stage.map(|stage| stage.to_string()), placed)
    }
}

/// The store and open Yard Log of the branch the directory `dir` is on, where it has one.
pub(super) fn open_at(dir: &str) -> Option<(YardStore, YardLog)> {
    let place = Place::locate(&YardGit::default(), Path::new(dir)).ok()?;
    place.branch.as_ref()?;
    let store = YardStore::new(place).ok()?;
    let Ok(Held::Log(log)) = store.read() else {
        return None;
    };
    (!log.is_closed()).then_some((store, *log))
}

/// The directory of the working tree of `event`'s agent: the worktree its session wrote in
/// whose Yard Log holds its working stage, else the directory the event names.
pub(super) fn working_dir(home: &Home, event: &Event) -> String {
    let agent = event.agent();
    let dir = Path::new(&event.dir);
    working_tree::resolve(Some(home), &agent, dir)
        .map_or_else(|_| event.dir.clone(), |tree| tree.display().to_string())
}

/// A tree's Yard Log, with its open submissions, as a batch opens it.
type Opened = Option<(YardStore, YardLog, Vec<String>)>;

/// Where each of `events` is kept, where its agent's working tree has its Yard Log open:
/// `working` finds that tree once for each agent and directory the batch names, and `open`
/// finds and reads its Yard Log once for each tree, however many events name it.
pub(super) fn arrivals(
    events: &[Event],
    mut working: impl FnMut(&Event) -> String,
    mut open: impl FnMut(&str) -> Option<(YardStore, YardLog)>,
) -> Vec<Option<Arrival>> {
    let mut trees: HashMap<(&str, &str, &str, &Who), String> = HashMap::new();
    let dirs: Vec<String> = events
        .iter()
        .map(|event| {
            let agent = (
                event.dir.as_str(),
                event.host.as_str(),
                event.session.as_str(),
                &event.who,
            );
            trees.entry(agent).or_insert_with(|| working(event)).clone()
        })
        .collect();
    // Each tree's Yard Log, with its open submissions, worked out once for the batch.
    let mut opened: HashMap<&str, Opened> = HashMap::new();
    let mut stages: HashMap<StageQuery, (Option<String>, Option<Placed>)> = HashMap::new();
    events
        .iter()
        .zip(&dirs)
        .map(|(event, dir)| {
            let (store, log, submissions) = opened
                .entry(dir.as_str())
                .or_insert_with(|| {
                    let (store, log) = open(dir)?;
                    let submissions = query::open_submissions(&log)
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    Some((store, log, submissions))
                })
                .as_ref()?;
            let (stage, placed) = stages
                .entry(StageQuery::of(event, dir))
                .or_insert_with_key(|query| query.place(log));
            Some(Arrival {
                stage: stage.clone(),
                open: submissions.clone(),
                placed: placed.clone(),
                store: store.clone(),
            })
        })
        .collect()
}
