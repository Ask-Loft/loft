//! Where each event of a batch is kept: its agent's working tree, that tree's open Yard Log, else
//! the open Yard Log that kept its agent's last event, else its session's main agent's, else, for
//! a T3 delegate, its launcher's (the Feature "Record a session's events"); and the stage the event counts
//! toward, the submissions open and where it lies on an Assembly's line, each as it stood when the event was
//! made, however late it arrives, and worked out once for the batch.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;
use yardlog::assembly::standing::placement;
use yardlog::session::past::{as_of, stood_until};
use yardlog::session::placed::Placed;
use yardlog::session::totals::Toward;
use yardlog::{Time, YardLog, query, stages};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;
use yardlog_store::{Held, Place, YardStore};

use crate::yard::branch::Branch;
use crate::yard::session::event::{Event, Who, agent_of};
use crate::yard::working_tree;

/// Where an event is kept: its agent's tree and branch, the stage it counts toward, the
/// submissions open when it was made, and where it lies on an Assembly's line.
pub(super) struct Arrival {
    pub(super) store: YardStore,
    /// Found through the working directory, without falling back to an earlier event.
    pub(super) direct: bool,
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
            delegate: None,
        }
    }
}

/// A Yard Log, by the top of the worktree that holds it and its branch.
pub(super) type LogAt = (String, String);

/// An agent, by its session's key and who it is in it.
pub(super) type AgentAt = (String, Who);

/// The Yard Log that kept each agent's last event.
pub(super) type Lasts = HashMap<AgentAt, LogAt>;

/// The launchers up the chain of each session whose main agent is a T3 delegate, by the session's
/// key, the nearest first.
pub(super) type Launchers = HashMap<String, Vec<AgentAt>>;

/// What the stage an event counts toward depends on: the Yard Log that keeps it, its agent,
/// whether a subagent's run starts, and the task it names, if any, where that is text; and the
/// moment of Yard Log it counts by, where it has changed since. A batch works out each one's stage
/// once.
#[derive(PartialEq, Eq, Hash)]
struct StageQuery<'a> {
    at: &'a LogAt,
    host: &'a str,
    session: &'a str,
    who: &'a Who,
    starting: bool,
    task: Named<'a>,
    then: Option<Time>,
}

/// The task an event names.
#[derive(PartialEq, Eq, Hash)]
enum Named<'a> {
    None,
    Task(&'a str),
    /// A `task` that is not text, which names no block.
    Unusable,
}

/// Where an agent stands in a Yard Log: its stage and, in an Assembly's, its place on the line, with
/// the submissions that are open there.
#[derive(Clone, Default)]
struct Stands {
    stage: Option<String>,
    placed: Option<Placed>,
    open: Vec<String>,
}

/// A Yard Log as it stood at the moment a batch asked of last, with the submissions open then: the next event is
/// mostly of the same moment, and each moment is a copy of the whole Yard Log.
#[derive(Default)]
struct Past<'a> {
    moment: Option<(&'a LogAt, Time)>,
    log: Option<(YardLog, Vec<String>)>,
}

impl<'a> Past<'a> {
    /// `log`, the Yard Log `at`, as it stood at `then`; none where that cannot be told.
    fn of(&mut self, at: &'a LogAt, log: &YardLog, then: Time) -> Option<&(YardLog, Vec<String>)> {
        if self.moment != Some((at, then)) {
            self.moment = Some((at, then));
            self.log = as_of(log, then).map(|log| {
                let open = open_in(&log);
                (log, open)
            });
        }
        self.log.as_ref()
    }
}

impl<'a> StageQuery<'a> {
    /// The query of `event`, which `log`, the Yard Log `at`, keeps.
    fn of(event: &'a Event, at: &'a LogAt, log: &YardLog) -> Self {
        Self {
            at,
            host: &event.host,
            session: &event.session,
            who: &event.who,
            starting: matches!(event.who, Who::Sub { .. }) && event.kind == "subagent.start",
            task: match event.posted.get("task").map(Value::as_str) {
                None => Named::None,
                Some(Some(id)) => Named::Task(id),
                Some(None) => Named::Unusable,
            },
            then: stood_until(log, event.at),
        }
    }

    /// The stage counted, by its key: the agent's working stage, or, as a subagent's run
    /// starts, the stage that run starts in. A posted task that is not text counts toward none.
    /// Where the stage lies in an Assembly's Yard Log, also where the event lies on its line. An event
    /// can arrive long after it was made, and counts where its agent stood then. Only Yard Log's own
    /// records say where that was: an event says no more than when it was made, and one whose moment
    /// they cannot tell of counts as it arrives, by `log` and what is `open` in it.
    fn place(&self, log: &YardLog, open: &[String], past: &mut Past<'a>) -> Stands {
        let past = self.then.and_then(|then| past.of(self.at, log, then));
        let (log, open) = past.map_or((log, open), |(log, open)| (log, open.as_slice()));
        let open = open.to_vec();
        let agent = agent_of(self.host, self.session, self.who);
        let task = match self.task {
            Named::None => None,
            Named::Task(id) => Some(id),
            Named::Unusable => {
                return Stands {
                    open,
                    ..Stands::default()
                };
            }
        };
        let stage = if self.starting {
            stages::starting_stage(log, &agent, task)
        } else {
            stages::working_stage(log, &agent, task)
        };
        let placed = stage.and_then(|_| placement::place(log, &agent, task));
        Stands {
            stage: stage.map(|stage| stage.to_string()),
            placed,
            open,
        }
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

/// The store and open Yard Log of `branch` in the worktree whose top is `tree`, whichever branch
/// the worktree is on now, where its folder is there.
pub(super) fn open_on((tree, branch): &LogAt) -> Option<(YardStore, YardLog)> {
    let store = Branch::on(Path::new(tree), branch)?.store;
    let Ok(Held::Log(log)) = store.read() else {
        return None;
    };
    (!log.is_closed()).then_some((store, *log))
}

/// The Yard Log each of `events` is kept in, in their order: the one `own` finds open in its
/// agent's working tree; else the first `opens` finds open of the one that kept its agent's last
/// event, the one that kept its session's main agent's, and those that kept each of its `launchers`'
/// and of that agent's main agent's, as `lasts` holds them when the batch arrives and the batch's
/// earlier events leave them. None where no open Yard Log keeps it.
pub(super) fn kept_at(
    events: &[Event],
    mut own: impl FnMut(usize) -> Option<LogAt>,
    mut opens: impl FnMut(&LogAt) -> bool,
    (mut lasts, launchers): (Lasts, &Launchers),
) -> Vec<Option<LogAt>> {
    let mut found = Vec::with_capacity(events.len());
    for (index, event) in events.iter().enumerate() {
        let key = event.session_key();
        let at = own(index).or_else(|| {
            let own = (key.clone(), event.who.clone());
            std::iter::once(&own)
                .chain(launchers.get(&key).into_iter().flatten())
                .flat_map(|(session, who)| [who, &Who::Main].map(|who| (session, who)))
                .filter_map(|(session, who)| lasts.get(&(session.clone(), who.clone())))
                .find(|last| opens(last))
                .cloned()
        });
        if let Some(at) = &at {
            lasts.insert((key, event.who.clone()), at.clone());
        }
        found.push(at);
    }
    found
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

/// `log`, kept by `store`, with its open submissions.
fn opened((store, log): (YardStore, YardLog)) -> (YardStore, YardLog, Vec<String>) {
    let submissions = open_in(&log);
    (store, log, submissions)
}

/// The submissions open in `log`, by their keys.
fn open_in(log: &YardLog) -> Vec<String> {
    let open = query::open_submissions(log);
    open.iter().map(ToString::to_string).collect()
}

/// How a batch finds the Yard Log that keeps each event: `working` finds its agent's working
/// tree, `open` the open Yard Log of a directory's branch, `open_on` the open Yard Log of a branch
/// in a worktree, and `lasts` holds the Yard Log that kept each agent's last event before the
/// batch, and `launchers` the agents that launched each session's.
pub(super) struct Finding<W, O, B> {
    pub(super) working: W,
    pub(super) open: O,
    pub(super) open_on: B,
    pub(super) lasts: Lasts,
    pub(super) launchers: Launchers,
}

/// Where each of `events` is kept, where an open Yard Log keeps it: the working tree is found
/// once for each agent and directory the batch names, and each Yard Log is found and read once
/// for each directory and each branch, however many events name it.
pub(super) fn arrivals<W, O, B>(events: &[Event], finding: Finding<W, O, B>) -> Vec<Option<Arrival>>
where
    W: FnMut(&Event) -> String,
    O: FnMut(&str) -> Option<(YardStore, YardLog)>,
    B: FnMut(&LogAt) -> Option<(YardStore, YardLog)>,
{
    let Finding {
        mut working,
        mut open,
        mut open_on,
        lasts,
        launchers,
    } = finding;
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
    // Each Yard Log, with its open submissions, by where it lies, and the one each directory's
    // branch holds, worked out once for the batch.
    let logs: RefCell<HashMap<LogAt, Opened>> = RefCell::new(HashMap::new());
    let mut at_dir: HashMap<&str, Option<LogAt>> = HashMap::new();
    let found = kept_at(
        events,
        |index| {
            let dir = dirs[index].as_str();
            let at = at_dir.entry(dir).or_insert_with(|| {
                let (store, log) = open(dir)?;
                let at = (
                    store.tree().display().to_string(),
                    store.branch().to_owned(),
                );
                let mut logs = logs.borrow_mut();
                logs.entry(at.clone())
                    .or_insert_with(|| Some(opened((store, log))));
                Some(at)
            });
            at.clone()
        },
        |at| {
            let mut logs = logs.borrow_mut();
            let held = logs
                .entry(at.clone())
                .or_insert_with(|| open_on(at).map(opened));
            held.is_some()
        },
        (lasts, &launchers),
    );
    let logs = logs.into_inner();
    let mut stages: HashMap<StageQuery, Stands> = HashMap::new();
    let mut past = Past::default();
    events
        .iter()
        .zip(&found)
        .zip(&dirs)
        .map(|((event, at), dir)| {
            let at = at.as_ref()?;
            let (store, log, submissions) = logs.get(at)?.as_ref()?;
            let query = StageQuery::of(event, at, log);
            let stands = stages.entry(query);
            let stands =
                stands.or_insert_with_key(|query| query.place(log, submissions, &mut past));
            let Stands {
                stage,
                placed,
                open,
            } = stands.clone();
            Some(Arrival {
                direct: at_dir[dir.as_str()].is_some(),
                stage,
                open,
                placed,
                store: store.clone(),
            })
        })
        .collect()
}
