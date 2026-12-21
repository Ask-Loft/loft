//! Shipping a split feature (the Feature "Ship a split feature"). A sub-assembly's merge reaches
//! its main Assembly: in one Act of the main's Yard Log, the main's task for the sub-assembly is
//! made done with the merge commit as the commit that completed it, and the main records that its
//! base moved by that merge. A sub-assembly's drop drops the main's task for it, with the drop's
//! reason. Each leaves a main that holds it already as it is. A main whose branch holds no commit
//! its base lacks, each of whose sub-assemblies merged or was dropped, ships on their merges once
//! the person approves its ship request, with no pull request of its own: the ship records how
//! each sub-assembly ended, ends the cycle as merged and closes Yard Log as shipped.

use super::Facts;
use super::sub_assembly::task_named;
use crate::actor::act::{Actor, Agent, Time};
use crate::assembly::advance::end_current;
use crate::assembly::answered;
use crate::assembly::gates::passing;
use crate::log::{Version, YardLog};
use crate::record::assembly::{
    Commit, Ending, Move, Moved, NamedSub, SplitShipped, SubEnded, SubEnding,
};
use crate::record::body::{Body, SubAssemblyLog, Task, TaskState};
use crate::record::intent::SubPlan;
use crate::record::keys::{BlockKey, Handle, VersionKey, YardLogKey};
use crate::record::line::{GateId, SHIP_APPROVED};

/// What a sub-assembly's merge or drop did to its main's task for it: the task's id, where the
/// sub-assembly runs, the main's revision, and whether the record made an Act, which it does not
/// where the main held it already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub task: Handle,
    pub sub: SubAssemblyLog,
    pub revision: u64,
    pub wrote: bool,
}

/// Why a main's task for a sub-assembly takes no record of its merge or its drop; nothing is
/// written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Untold {
    #[error("Yard Log of `{branch}` is not an Assembly's, so it holds no task for a sub-assembly")]
    Plain { branch: String },
    #[error("Yard Log of `{branch}` is closed")]
    Closed { branch: String },
    #[error("the main Assembly on `{branch}` holds no task `{task}`")]
    NoTask { branch: String, task: String },
    #[error(
        "the task `{task}` names no sub-assembly in `subAssembly`: only the merge or the drop of a \
         sub-assembly is recorded for a task of its main"
    )]
    Unnamed { task: Handle },
    #[error(
        "the task `{task}` names the sub-assembly {number}, which has not started: only a started \
         sub-assembly merges or is dropped"
    )]
    Unstarted { task: Handle, number: u32 },
    #[error("the task `{task}` names another sub-assembly, {key}")]
    Other { task: Handle, key: YardLogKey },
    #[error("the task `{task}` is dropped: a dropped sub-assembly's merge is not recorded")]
    Dropped { task: Handle },
    #[error("the task `{task}` is done: its sub-assembly merged, and is not dropped")]
    Done { task: Handle },
}

/// A main's task for a started sub-assembly: its block's key and id, the task, the sub-assembly's
/// number and where it runs.
struct SubTask<'a> {
    key: BlockKey,
    id: &'a Handle,
    task: &'a Task,
    number: u32,
    started: &'a SubAssemblyLog,
}

impl SubTask<'_> {
    /// What the record of the sub-assembly's merge or drop tells, before it writes anything.
    fn told(&self, main: &YardLog) -> Told {
        Told {
            task: self.id.clone(),
            sub: self.started.clone(),
            revision: main.root.revision,
            wrote: false,
        }
    }
}

/// The task of `main` named by its id or its key, for a started sub-assembly, which is the Yard
/// Log `from` where one is given.
fn sub_task<'a>(
    main: &'a YardLog,
    named: &str,
    from: Option<YardLogKey>,
) -> Result<SubTask<'a>, Untold> {
    let branch = || main.root.branch.clone();
    if main.assembly().is_none() {
        return Err(Untold::Plain { branch: branch() });
    }
    if main.is_closed() {
        return Err(Untold::Closed { branch: branch() });
    }
    let (block, task) = task_named(main, named).ok_or_else(|| Untold::NoTask {
        branch: branch(),
        task: named.to_owned(),
    })?;
    let id = || block.id.clone();
    let sub = (task.sub_assembly.as_ref()).ok_or_else(|| Untold::Unnamed { task: id() })?;
    let started = (sub.started.as_ref()).ok_or_else(|| Untold::Unstarted {
        task: id(),
        number: sub.number,
    })?;
    if from.is_some_and(|from| from != started.key) {
        return Err(Untold::Other {
            task: id(),
            key: started.key,
        });
    }
    Ok(SubTask {
        key: block.key,
        id: &block.id,
        task,
        number: sub.number,
        started,
    })
}

/// The split of the Assembly whose Yard Log is `log`, by its agreed intent: empty where it holds
/// none.
fn split(log: &YardLog) -> &[SubPlan] {
    answered::asked(log).map_or(&[], |intent| &intent.split[..])
}

/// The sub-assembly `number` of the main whose Yard Log is `main`, as its records name it: by the
/// name its split gives it, else by its branch, else by its number.
fn named_sub(main: &YardLog, number: u32, started: Option<&SubAssemblyLog>) -> NamedSub {
    let planned = (1..).zip(split(main)).find(|(at, _)| *at == number);
    let name = (planned.and_then(|(_, planned)| planned.name.clone()))
        .or_else(|| started.map(|started| started.branch.clone()))
        .unwrap_or_else(|| format!("sub-assembly {number}"));
    NamedSub {
        number,
        name,
        key: started.map(|started| started.key),
    }
}

/// Writes `task` as a new version of the block `key` of `main`, with `act`.
fn push_task(main: &mut YardLog, key: BlockKey, task: Task, act: &crate::actor::act::Act) {
    let block = super::block_mut(main, key).expect("the task is held");
    block.versions.push(Version {
        key: VersionKey::mint(),
        act: act.clone(),
        arrived: None,
        body: Body::Task(task),
    });
}

/// Records in `main` the merge of the sub-assembly its task `named`, by its id or its key, names,
/// by `commit`, as `agent` at `at`: in one Act, the task made done with `commit` as the commit
/// that completed it, and the move of the base by that merge. A task done with `commit` and a move
/// recorded already are left as they are, and where both are, nothing is written. `from`, where
/// given, is the sub-assembly's Yard Log, which the task names.
///
/// # Errors
///
/// `main` is plain or closed, holds no such task, or the task names no sub-assembly, one that has
/// not started or another than `from`, or is dropped.
pub fn record_merged(
    main: &mut YardLog,
    named: &str,
    (commit, from): (&str, Option<YardLogKey>),
    (agent, at): (&Agent, Time),
) -> Result<Told, Untold> {
    let held = sub_task(main, named, from)?;
    let (task, number) = (held.task, held.number);
    if task.state == TaskState::Dropped {
        return Err(Untold::Dropped {
            task: held.id.clone(),
        });
    }
    let done = task.state == TaskState::Done && task.commit.as_deref() == Some(commit);
    let moved = (main.assembly().into_iter().flat_map(|a| &a.moves)).any(|recorded| {
        matches!(&recorded.how, Moved::Merged { sub, commit: by } if sub.number == number && by == commit)
    });
    let merged = Task {
        state: TaskState::Done,
        reason: None,
        commit: Some(commit.to_owned()),
        ..task.clone()
    };
    let named_sub = named_sub(main, number, Some(held.started));
    let (key, mut told) = (held.key, held.told(main));
    if done && moved {
        return Ok(told);
    }
    let act = super::act(main, at, Actor::Agent(agent.clone()));
    if !done {
        push_task(main, key, merged, &act);
    }
    if !moved {
        let assembly = main.root.assembly.as_deref_mut().expect("checked above");
        assembly.moves.push(Move {
            act,
            how: Moved::Merged {
                sub: named_sub,
                commit: commit.to_owned(),
            },
        });
    }
    told.revision = main.root.revision;
    told.wrote = true;
    Ok(told)
}

/// Records in `main` the drop of the sub-assembly `from`, which its task `named`, by its id or
/// its key, names, for the person's `reason`, as `agent` at `at`: the task dropped with that
/// reason, in one Act. A task dropped already is left as it is, and nothing is written.
///
/// # Errors
///
/// `main` is plain or closed, holds no such task, or the task names no sub-assembly, one that has
/// not started or another than `from`, or is done.
pub fn record_dropped(
    main: &mut YardLog,
    named: &str,
    (reason, from): (&str, YardLogKey),
    (agent, at): (&Agent, Time),
) -> Result<Told, Untold> {
    let held = sub_task(main, named, Some(from))?;
    let (key, mut told) = (held.key, held.told(main));
    match held.task.state {
        TaskState::Dropped => return Ok(told),
        TaskState::Done => return Err(Untold::Done { task: told.task }),
        TaskState::Open | TaskState::Active => {}
    }
    let dropped = Task {
        state: TaskState::Dropped,
        reason: Some(reason.to_owned()),
        commit: None,
        ..held.task.clone()
    };
    let act = super::act(main, at, Actor::Agent(agent.clone()));
    push_task(main, key, dropped, &act);
    told.revision = main.root.revision;
    told.wrote = true;
    Ok(told)
}

/// Why a main Assembly does not ship on its sub-assemblies' merges; nothing is recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unshippable {
    #[error("only an Assembly ships, and this Yard Log is plain")]
    Plain,
    #[error("the Assembly is shipped already")]
    Shipped,
    #[error("the Assembly is dropped")]
    Dropped,
    #[error("Yard Log is closed")]
    Closed,
    #[error(
        "the Assembly's agreed intent holds no split, so it is no main Assembly and has no \
         sub-assemblies to ship on: ship it by pull request, recording it with `loft yard \
         assembly pr` once the person approves its ship request"
    )]
    Unsplit,
    #[error(
        "the gate `ship-approved` has not passed: a main Assembly ships on its sub-assemblies' \
         merges once the person approves its ship request"
    )]
    Unapproved,
    #[error(
        "the branch holds the commit {hash} \"{subject}\", which its base `{base}` lacks: ship the \
         Assembly by pull request, recording it with `loft yard assembly pr`"
    )]
    Ahead {
        hash: String,
        subject: String,
        base: String,
    },
    #[error(
        "the base `{base}`, as git last fetched it, names no commit git holds or shares no history \
         with the branch, so whether the branch holds a commit it lacks is not known: fetch it, \
         then ship"
    )]
    Unfetched { base: String },
    #[error(
        "the sub-assembly {number}, \"{name}\", is neither shipped nor dropped: record its merge \
         with `loft yard assembly pr`, or drop it, before the main ships"
    )]
    Unfinished { number: u32, name: String },
}

/// How the sub-assembly `number` of the split of the main whose Yard Log is `log` ended: merged,
/// by the commit of the last move of its merge, where the task that names it is done and such a
/// move is recorded, or dropped, where that task is dropped; none where neither.
fn ended(log: &YardLog, number: u32) -> Option<SubEnded> {
    let (task, started) = log.blocks().find_map(|block| match &block.current().body {
        Body::Task(task) => (task.sub_assembly.as_ref())
            .filter(|sub| sub.number == number)
            .map(|sub| (task, sub.started.as_ref())),
        _ => None,
    })?;
    let sub = named_sub(log, number, started);
    let how = match task.state {
        TaskState::Done => {
            let mut moves = log.assembly().into_iter().flat_map(|a| &a.moves).rev();
            let commit = moves.find_map(|held| match &held.how {
                Moved::Merged { sub, commit } if sub.number == number => Some(commit),
                Moved::Merged { .. } => None,
            })?;
            SubEnding::Merged {
                commit: commit.clone(),
            }
        }
        TaskState::Dropped => SubEnding::Dropped {
            reason: task.reason.clone(),
        },
        TaskState::Open | TaskState::Active => return None,
    };
    Some(SubEnded { sub, how })
}

/// Ships the main Assembly whose Yard Log is `log` on its sub-assemblies' merges, as `agent` at
/// `at`, its branch holding `ahead`, the commits its base lacks, none where git could not tell
/// them: records how each sub-assembly of its split ended, ends the cycle as merged and closes
/// Yard Log as shipped. Gives Yard Log's revision.
///
/// # Errors
///
/// Yard Log is plain or closed; the Assembly is shipped or dropped, or holds no split; or else
/// each of these that holds: the person has not approved the ship request, the branch holds a
/// commit its base lacks or git could not tell, and a sub-assembly is neither shipped nor dropped.
pub fn ship(
    log: &mut YardLog,
    ahead: Option<&[Commit]>,
    facts: &Facts,
    (agent, at): (&Agent, Time),
) -> Result<u64, Vec<Unshippable>> {
    let assembly = log.assembly().ok_or_else(|| vec![Unshippable::Plain])?;
    if assembly.dropped.is_some() {
        return Err(vec![Unshippable::Dropped]);
    }
    if assembly.merge_recorded() {
        return Err(vec![Unshippable::Shipped]);
    }
    if log.is_closed() {
        return Err(vec![Unshippable::Closed]);
    }
    let split = split(log);
    if split.is_empty() {
        return Err(vec![Unshippable::Unsplit]);
    }
    let mut refused = Vec::new();
    let gate = GateId::parse(SHIP_APPROVED).expect("the gate of Ship");
    if passing(log, &gate).is_none() {
        refused.push(Unshippable::Unapproved);
    }
    let base = || log.root.base.clone();
    match ahead {
        Some(ahead) => refused.extend(ahead.iter().map(|commit| Unshippable::Ahead {
            hash: commit.hash.clone(),
            subject: commit.subject.clone(),
            base: base(),
        })),
        None => refused.push(Unshippable::Unfetched { base: base() }),
    }
    let mut subs = Vec::new();
    for number in (1..).take(split.len()) {
        match ended(log, number) {
            Some(sub) => subs.push(sub),
            None => refused.push(Unshippable::Unfinished {
                number,
                name: named_sub(log, number, None).name,
            }),
        }
    }
    if !refused.is_empty() {
        return Err(refused);
    }
    let act = super::act(log, at, Actor::Agent(agent.clone()));
    let assembly = log.root.assembly.as_deref_mut().expect("checked above");
    assembly.shipped = Some(SplitShipped {
        act: act.clone(),
        subs,
    });
    end_current(assembly, Ending::Merged, &act, facts);
    super::respond::withdraw_open(log, &act);
    log.root.closed = Some(act);
    Ok(log.root.revision)
}
