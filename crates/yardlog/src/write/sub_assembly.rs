//! Starting a sub-assembly (the Feature "Start a sub-assembly"). Its main Assembly, at Build with
//! its plan approved, names in an open task the sub-assembly of its split that works it, which
//! starts once no sub-assembly its `waitsOn` names is neither shipped nor dropped. The
//! sub-assembly's Yard Log opens as an Assembly's whose root names the main's Yard Log, the main's
//! stage that holds the task and the task as its parent, on the main's base branch, under the
//! name the split gives it. The person agreed its intent when they agreed the main's: its cycle at
//! Order ends at once as accepted in the main, its `order` stage holding the main's agreed intent
//! with only the aims the split gives it, the size the split gives it and no split, and its next
//! cycle starts at Specify. The main's task records, in a write of its own made before the
//! sub-assembly's Yard Log is saved, the sub-assembly's Yard Log and branch, and stays open; where
//! that Yard Log then cannot be saved, or a start cut short never saved it, the record is taken
//! back.

use crate::actor::act::{Actor, Agent, Time};
use crate::assembly::sub_assemblies::waits::{self, Readiness};
use crate::assembly::{answered, ended, gates};
use crate::input::{AnswerInput, ApprovalInput, Input, IntentInput, Request};
use crate::log::{Block, MainRef, Parent, Version, YardLog};
use crate::record::assembly::{Accepted, Ending};
use crate::record::body::{Approval, Body, SubAssemblyLog, Task, TaskState};
use crate::record::intent::{Intent, SizeSource, Sizing, SubPlan};
use crate::record::keys::{BlockKey, Handle, Key, StageKey, YardLogKey};
use crate::record::line::{BUILD, GateId, INTENT_AGREED, ORDER, PLAN_APPROVED, SPECIFY, StationId};

use super::start::{Start, opened};
use super::{Refusal, Written};

/// What a sub-assembly takes from its main, read before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FromMain {
    /// The main's Yard Log and its task for the sub-assembly.
    pub main: MainRef,
    /// The main's stage that holds the task.
    pub opened_by: StageKey,
    /// The task's id in the main.
    pub task: Handle,
    /// The main's base branch, which the sub-assembly merges into.
    pub base: String,
    /// The sub-assembly's name, as the split gives it.
    pub name: Option<String>,
    /// The sub-assembly's intent, as its `order` stage holds it.
    pub intent: Approval,
    /// The person's approval of the main's intent.
    pub accepted: Accepted,
}

/// Why a sub-assembly does not start from its main, or the main's task does not record it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unsplit {
    #[error(
        "Yard Log of `{branch}` is not an Assembly's: only a main Assembly splits into \
         sub-assemblies"
    )]
    Plain { branch: String },
    #[error(
        "Yard Log of `{branch}` is a sub-assembly's, and a sub-assembly is not split again: \
         start each sub-assembly from the main Assembly"
    )]
    SubAssembly { branch: String },
    #[error("Yard Log of `{branch}` is closed")]
    Closed { branch: String },
    #[error(
        "the main Assembly on `{branch}` is at `{station}`: its sub-assemblies start at `build`, \
         once the person approves its plan"
    )]
    Station { branch: String, station: String },
    #[error(
        "the main Assembly on `{branch}` is at `build`, and the person has not approved its plan: \
         its sub-assemblies start once they do"
    )]
    Unplanned { branch: String },
    #[error("the main Assembly on `{branch}` holds no task `{task}`")]
    NoTask { branch: String, task: String },
    #[error("the task `{task}` is `{state}`: a sub-assembly starts for an open task")]
    NotOpen { task: Handle, state: &'static str },
    #[error("the task `{task}` names no sub-assembly of the split in `subAssembly`")]
    Unnamed { task: Handle },
    #[error("the task `{task}` names a sub-assembly that started already, on `{branch}`")]
    Started { task: Handle, branch: String },
    #[error(
        "{sub} waits on {waited}, neither shipped nor dropped: it starts once each it waits on has \
         merged, and the main's last session is told once the last of them merges"
    )]
    Waiting { sub: String, waited: String },
}

/// What the sub-assembly whose start names the task `named`, by its id or its key, takes from
/// `main`, its main's Yard Log.
///
/// # Errors
///
/// `main` is plain, a sub-assembly's, closed, not at Build or with its plan not approved; or the
/// task is not one of its, is not open, names no sub-assembly of the split, or names one that has
/// started.
pub fn from_main(main: &YardLog, named: &str) -> Result<FromMain, Unsplit> {
    let branch = main.root.branch.clone();
    let assembly = main.assembly().ok_or_else(|| Unsplit::Plain {
        branch: branch.clone(),
    })?;
    if main.is_sub_assembly() {
        return Err(Unsplit::SubAssembly { branch });
    }
    if main.is_closed() || ended(assembly, false) {
        return Err(Unsplit::Closed { branch });
    }
    let station = assembly.current().map(|cycle| cycle.station.as_str());
    if station != Some(BUILD) {
        let station = station.unwrap_or(ORDER).to_owned();
        return Err(Unsplit::Station { branch, station });
    }
    if !gates::passed(main, &gate(PLAN_APPROVED)) {
        return Err(Unsplit::Unplanned { branch });
    }
    let (block, task) = task_named(main, named).ok_or_else(|| Unsplit::NoTask {
        branch: branch.clone(),
        task: named.to_owned(),
    })?;
    let planned = planned(main, block, task)?;
    let (_, agreed) = gates::intent(main).ok_or(Unsplit::Unnamed {
        task: block.id.clone(),
    })?;
    let (approved, response) =
        gates::passing(main, &gate(INTENT_AGREED)).ok_or(Unsplit::Unnamed {
            task: block.id.clone(),
        })?;
    let (stage, _) = main.block(block.key).expect("the task is held");
    Ok(FromMain {
        main: MainRef {
            key: main.root.key,
            task: block.key,
        },
        opened_by: stage.stage.key.stage(),
        task: block.id.clone(),
        base: main.root.base.clone(),
        name: planned.name.clone(),
        intent: narrowed(agreed, planned),
        accepted: gates::accepted_by(main, approved, response),
    })
}

fn gate(id: &str) -> GateId {
    GateId::parse(id).expect("a gate's id")
}

/// The task of `log` named by its id or its key.
pub(super) fn task_named<'a>(log: &'a YardLog, named: &str) -> Option<(&'a Block, &'a Task)> {
    let block = match Key::parse(named) {
        Ok(key) => log.block(BlockKey::new(key)).map(|(_, block)| block),
        Err(_) => Handle::parse(named).ok().and_then(|id| log.find(&id)),
    }?;
    match &block.current().body {
        Body::Task(task) => Some((block, task)),
        _ => None,
    }
}

/// The sub-assembly of `main`'s split that the open task `task`, of the block `block`, names, that
/// has not started and that waits on none that is neither shipped nor dropped.
fn planned<'a>(main: &'a YardLog, block: &Block, task: &Task) -> Result<&'a SubPlan, Unsplit> {
    let (number, planned) = unstarted(main, block, task)?;
    let Some(Readiness::Waiting(at_work)) = waits::readiness(main, number) else {
        return Ok(planned);
    };
    let intent = answered::asked(main);
    let named = |number: u32| {
        let planned = intent.and_then(|intent| answered::sub(intent, number));
        match planned.and_then(|planned| planned.name.as_deref()) {
            Some(name) => format!("the sub-assembly {number} (\"{name}\")"),
            None => format!("the sub-assembly {number}"),
        }
    };
    let waited: Vec<String> = at_work.into_iter().map(named).collect();
    Err(Unsplit::Waiting {
        sub: named(number),
        waited: waited.join(" and "),
    })
}

/// The sub-assembly of `main`'s split, with its number, that the open task `task`, of the block
/// `block`, names and that has not started.
fn unstarted<'a>(
    main: &'a YardLog,
    block: &Block,
    task: &Task,
) -> Result<(u32, &'a SubPlan), Unsplit> {
    let id = || block.id.clone();
    if task.state != TaskState::Open {
        return Err(Unsplit::NotOpen {
            task: id(),
            state: task.state.as_str(),
        });
    }
    let sub = task
        .sub_assembly
        .as_ref()
        .ok_or_else(|| Unsplit::Unnamed { task: id() })?;
    if let Some(started) = &sub.started {
        return Err(Unsplit::Started {
            task: id(),
            branch: started.branch.clone(),
        });
    }
    (gates::agreed(main).and_then(|intent| answered::sub(intent, sub.number)))
        .map(|planned| (sub.number, planned))
        .ok_or_else(|| Unsplit::Unnamed { task: id() })
}

/// The main's agreed intent `agreed` as the sub-assembly `planned` holds it: the aims the split
/// gives it, the size the split gives it, and no split.
fn narrowed(agreed: &Version, planned: &SubPlan) -> Approval {
    let Body::Approval(approval) = &agreed.body else {
        unreachable!("the intent is an approval");
    };
    let aims = (1..).zip(&approval.intent.aims);
    let size = planned.size.map(|size| Sizing {
        size,
        source: SizeSource::Split,
        reach: None,
    });
    Approval {
        intent: Intent {
            aims: (aims.filter(|(number, _)| planned.aims.contains(number)))
                .map(|(_, aim)| aim.clone())
                .collect(),
            size,
            split: Vec::new(),
            ..approval.intent.clone()
        },
        ..approval.clone()
    }
}

/// Opens the sub-assembly's Yard Log as `start` says, on what it takes from its main, `from`: on
/// the main's base branch, under the split's name, its cycle at Order ended as accepted in the
/// main and the next started at Specify, its `order` stage holding its intent as the block
/// `intent`, and its root naming the main as its parent. Nothing is put to the person.
///
/// # Errors
///
/// The first write is refused, which a well-formed intent never causes.
pub fn start(start: &Start, from: &FromMain) -> Result<(YardLog, Written), Refusal> {
    let start = Start {
        base: from.base.clone(),
        name: from.name.clone(),
        ..start.clone()
    };
    let station = |id: &str| StationId::parse(id).expect("a station's id");
    let intent = Input {
        id: Handle::parse("intent").expect("an id"),
        stage: Some(Handle::parse(ORDER).expect("an id")),
        after: None,
        request: Request::Approval(given(&from.intent)),
    };
    let accepted = Ending::Accepted(Box::new(from.accepted.clone()));
    let stations = [station(ORDER), station(SPECIFY)];
    let (mut log, written) = opened(&start, &stations, Some(&accepted), vec![intent])?;
    log.root.parent = Some(Parent {
        key: from.main.key,
        opened_by: from.opened_by,
        task: Some(from.main.task),
    });
    Ok((log, written))
}

/// The approval `approval` as a batch gives it, whole.
fn given(approval: &Approval) -> ApprovalInput {
    let intent = &approval.intent;
    ApprovalInput {
        title: approval.title.clone(),
        markdown: approval.markdown.clone(),
        gate: approval.gate.clone(),
        intent: IntentInput {
            aims: Some(intent.aims.clone()),
            keeps: Some(intent.keeps.clone()),
            leaves_out: Some(intent.leaves_out.clone()),
            size: intent.size,
            split: Some(Vec::new()),
        },
        answer: AnswerInput {
            answers: None,
            open: None,
        },
    }
}

/// Records in `main` that the sub-assembly its task `task` names has started, as the Yard Log
/// `key` on `branch`, by `agent` at `at`: a new version of the task, which stays open. Gives
/// `main`'s revision.
///
/// # Errors
///
/// `main` is closed, or holds the task no longer open, naming no sub-assembly or naming one that
/// has started.
pub fn record_started(
    main: &mut YardLog,
    task: BlockKey,
    (key, branch): (YardLogKey, &str),
    (agent, at): (&Agent, Time),
) -> Result<u64, Unsplit> {
    if main.is_closed() {
        return Err(Unsplit::Closed {
            branch: main.root.branch.clone(),
        });
    }
    let held = main
        .block(task)
        .and_then(|(_, block)| match &block.current().body {
            Body::Task(held) => Some((block, held)),
            _ => None,
        });
    let (block, held) = held.ok_or_else(|| Unsplit::NoTask {
        branch: main.root.branch.clone(),
        task: task.to_string(),
    })?;
    planned(main, block, held)?;
    let mut started = held.clone();
    if let Some(sub) = &mut started.sub_assembly {
        sub.started = Some(SubAssemblyLog {
            key,
            branch: branch.to_owned(),
        });
    }
    let act = super::act(main, at, Actor::Agent(agent.clone()));
    super::push_task(main, task, started, &act);
    Ok(main.root.revision)
}

/// The task of `main` named `named`, by its id or its key, with the Yard Log it records as the
/// sub-assembly that started for it, where it records one: a start cut short records one it never
/// saved, which only the caller can look for.
#[must_use]
pub fn recorded_start<'a>(
    main: &'a YardLog,
    named: &str,
) -> Option<(BlockKey, &'a SubAssemblyLog)> {
    let (block, task) = task_named(main, named)?;
    Some((block.key, task.sub_assembly.as_ref()?.started.as_ref()?))
}

/// Takes back from `main` the start that [`record_started`] recorded in its task `task` for the
/// Yard Log `key`, where that Yard Log could not be saved or a start cut short never saved it, by
/// `agent` at `at`: a new version of the task that names its sub-assembly as not started, so that
/// a start can be made again. Gives
/// `main`'s revision; none, and nothing changed, where the task records no start of `key`.
pub fn release_started(
    main: &mut YardLog,
    task: BlockKey,
    key: YardLogKey,
    (agent, at): (&Agent, Time),
) -> Option<u64> {
    let (_, block) = main.block(task)?;
    let Body::Task(held) = &block.current().body else {
        return None;
    };
    let named = held.sub_assembly.as_ref()?;
    named
        .started
        .as_ref()
        .filter(|started| started.key == key)?;
    let mut released = held.clone();
    if let Some(sub) = &mut released.sub_assembly {
        sub.started = None;
    }
    let act = super::act(main, at, Actor::Agent(agent.clone()));
    super::push_task(main, task, released, &act);
    Some(main.root.revision)
}
