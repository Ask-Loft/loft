//! `loft yard task` (the Change a task in place Feature): the fields given applied to a task as
//! Yard Log holds it under its lock, with no revision to base the change on; or, with
//! `--release`, the calling agent's active tasks returned to `open` in one write. A change that
//! leaves every task as it was writes nothing.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::record::body::{TaskState, TaskType};
use yardlog::write::task_change::{TaskChange, TaskPatch};
use yardlog::write::{Context, Facts, Refusal};
use yardlog::{Actor, Agent, Handle, YardLog, stages};
use yardlog_store::Held;
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::yard::args::{Beyond, TaskArgs};
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::commands::read::base_facts::{self, Learn};
use crate::yard::failure::{self, Failure};
use crate::yard::now;
use crate::yard::working_tree::{self, Follows, wrote};

pub const SCHEMA: &str = "loft-yard-task/1";

/// What the command changes.
enum Target {
    Task(Handle, TaskPatch),
    Release,
}

/// What a change did, at the revision it left Yard Log at.
struct Done {
    revision: u64,
    /// The task changed, by its id, with its state after the change.
    task: Option<(Handle, TaskState)>,
    /// The tasks released.
    released: Option<Vec<Handle>>,
}

/// Why a change wrote nothing: refused, with no Yard Log to change, or with nothing to change.
pub(in crate::yard) enum Stop<T> {
    Refused(Refusal),
    Absent,
    Unchanged(T),
}

/// What a change applied to Yard Log as it stands: the value it gives, with whether it wrote.
pub(in crate::yard) type Change<T> = Result<(bool, T), Refusal>;

/// What a change under the lock left: Yard Log as it was held before, and the change's value or
/// why it wrote nothing.
pub(in crate::yard) type Locked<T> = (Held, Result<T, Stop<T>>);

/// Applies `change` as `agent` to the branch's Yard Log as it stands under its lock, with no
/// revision to base it on: Yard Log as it was held before, and the value the change gave, or why
/// it wrote nothing. The change is given what git and the machine know for an Assembly, so that a
/// task made done records the branch's head, and, where it `may_activate` a task, the rebase that
/// waits on the person. The `loft yard task` command and the adapters that change tasks
/// in-process share it.
pub(in crate::yard) fn under_lock<T>(
    branch: &Branch,
    agent: &Agent,
    may_activate: bool,
    change: impl FnOnce(&mut YardLog, &Context, &Facts) -> Change<T>,
) -> Result<Locked<T>, Failure> {
    let settler = agent.clone();
    let at = now()?;
    let held = branch.open(at, || Ok(Actor::Agent(settler)))?;
    let held = crate::yard::session::carry_on::carry_on(branch, held, agent, at)?;
    branch.refuse_if_merged(&held)?;
    // A task is not made active while a rebase waits on the person (the Feature "Follow the
    // base"); no other change of a task reads the base.
    let learn = Learn {
        rebase: may_activate,
        ..Learn::default()
    };
    let base = base_facts::learned(branch, &held, &learn);
    let applied = branch.update(|current| {
        let Some(mut log) = current else {
            return Err(Unapplied::Refused(Stop::Absent));
        };
        let context = Context {
            at: now().map_err(Unapplied::Failed)?,
            agent: agent.clone(),
            base: None,
            send: false,
        };
        let facts = branch.facts_with(&log, base).map_err(Unapplied::Failed)?;
        yardlog::write::upgrade_format(&mut log);
        match change(&mut log, &context, &facts) {
            Ok((true, value)) => Ok((log, value)),
            Ok((false, value)) => Err(Unapplied::Refused(Stop::Unchanged(value))),
            Err(refusal) => Err(Unapplied::Refused(Stop::Refused(refusal))),
        }
    })?;
    if applied.is_ok() {
        wrote(agent, branch.tree(), now()?);
    }
    Ok((held, applied))
}

/// Returns the active tasks of `agent`, whose work in `dir` ended, to `open`, as `loft yard task
/// --release` does: in the Yard Log of each worktree its session wrote in, or a T3 delegate's
/// launchers did, and of the one that holds `dir`, as far as each is still there and holds an open
/// one with such a task, and with nothing locked or served of a tree that does not. A worktree
/// whose Yard Log does not take it keeps no other from its release.
pub(in crate::yard) fn release(agent: &Agent, dir: &Path, port: u16) {
    let home = Home::from_env();
    let searched = home.and_then(|home| working_tree::searched(&home, agent, dir).ok());
    let searched = searched.unwrap_or_default();
    let locate = |dir: &Path| Branch::locate(dir, Beyond { port }).ok();
    let own = locate(dir).filter(|own| {
        let held = own.store.read();
        let holds = |held: &Held| branch::log_of(held).is_some_and(|log| works_on(log, agent));
        !searched.iter().any(|each| each.tree == own.tree()) && held.is_ok_and(|held| holds(&held))
    });
    let others = searched.iter().filter(|each| works_on(&each.log, agent));
    for branch in others.filter_map(|each| locate(&each.tree)).chain(own) {
        let _ = release_in(&branch, agent);
    }
}

/// Whether a task of `log` that `agent` is assigned is active.
fn works_on(log: &YardLog, agent: &Agent) -> bool {
    let mut tasks = stages::assigned_to(log, agent);
    tasks.any(|(_, _, task)| task.state == TaskState::Active)
}

/// [`release`] in the Yard Log of `branch`.
fn release_in(branch: &Branch, agent: &Agent) -> Result<(), Failure> {
    if !branch.merged(&branch.store.read()?)? {
        // Reassigned or finished since it was read, a task is left as it is.
        let (_, _done) = under_lock(branch, agent, false, |log, context, facts| {
            apply(log, &Target::Release, context, facts)
        })?;
    }
    Ok(())
}

pub fn run(root: &Path, args: TaskArgs) -> Finished {
    let as_json = args.output.json();
    let done = attempt(root, args);
    failure::end(SCHEMA, as_json, done, |outcome, fields| {
        let what = match (&fields["task"], &fields["released"]) {
            (Value::String(task), _) => format!("Task `{task}` is {}", fields["state"]),
            (_, Value::Array(ids)) if !ids.is_empty() => format!("Released {}", words(ids)),
            _ => "No active task to release".to_owned(),
        };
        format!(
            "{what} ({outcome}); Yard Log at revision {}",
            fields["revision"]
        )
    })
}

fn words(ids: &[Value]) -> String {
    let ids: Vec<String> = ids
        .iter()
        .map(|id| format!("`{}`", id.as_str().unwrap_or_default()))
        .collect();
    ids.join(", ")
}

fn attempt(dir: &Path, args: TaskArgs) -> Result<(&'static str, Value), Failure> {
    let target = target(&args)?;
    let caller = Caller::new(&args.writer.clone().into());
    let dir = working_tree::target(
        dir,
        args.writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(&dir, args.beyond)?;
    let activates =
        matches!(&target, Target::Task(_, patch) if patch.state == Some(TaskState::Active));
    let (held, applied) = under_lock(&branch, caller.agent(), activates, |log, context, facts| {
        apply(log, &target, context, facts)
    })?;
    let (outcome, done) = match applied {
        Ok(done) => (outcome(&target), done),
        Err(Stop::Unchanged(done)) => ("unchanged", done),
        Err(Stop::Absent) if matches!(target, Target::Release) => (
            "unchanged",
            Done {
                revision: 0,
                task: None,
                released: Some(Vec::new()),
            },
        ),
        Err(Stop::Absent) => return Err(branch.refused(&held, vec![branch::absent()])),
        Err(Stop::Refused(refusal)) => {
            return Err(super::write::refusal_of(
                &branch,
                &branch.store.read()?,
                &refusal,
            ));
        }
    };
    let mut fields = branch.fields(done.revision);
    if let Some((task, state)) = done.task {
        fields["task"] = json!(task.as_str());
        fields["state"] = json!(state.as_str());
    }
    if let Some(released) = done.released {
        fields["released"] = json!(released.iter().map(Handle::as_str).collect::<Vec<_>>());
    }
    Ok((outcome, fields))
}

const fn outcome(target: &Target) -> &'static str {
    match target {
        Target::Task(..) => "changed",
        Target::Release => "released",
    }
}

/// The change the arguments ask for; an id that cannot name a block is a usage error.
fn target(args: &TaskArgs) -> Result<Target, Failure> {
    let Some(id) = &args.id else {
        return Ok(Target::Release);
    };
    let id = Handle::parse(id).map_err(|error| Failure::Usage(format!("<ID>: {error}")))?;
    let patch = TaskPatch {
        state: (args.state.as_deref()).map(|word| TaskState::parse(word).expect("clap checks it")),
        reason: args.reason.clone(),
        title: args.title.clone(),
        detail: args.detail.clone(),
        kind: (args.kind.as_deref()).map(|word| TaskType::parse(word).expect("clap checks it")),
        mirror: args.mirror,
    };
    Ok(Target::Task(id, patch))
}

/// Applies the change to Yard Log as it is under its lock: what it did, and whether it wrote.
fn apply(log: &mut YardLog, target: &Target, context: &Context, facts: &Facts) -> Change<Done> {
    let change = match target {
        Target::Task(id, patch) => {
            yardlog::write::task_change::change_task(log, id, patch, context, facts)
        }
        Target::Release => yardlog::write::task_change::release(log, &context.agent, context),
    }?;
    let (changed, tasks) = match change {
        TaskChange::Changed { tasks, .. } => (true, tasks),
        TaskChange::Unchanged => (false, Vec::new()),
    };
    let done = Done {
        revision: log.root.revision,
        task: match target {
            Target::Task(id, _) => Some((id.clone(), state_of(log, id))),
            Target::Release => None,
        },
        released: matches!(target, Target::Release).then_some(tasks),
    };
    Ok((changed, done))
}

fn state_of(log: &YardLog, id: &Handle) -> TaskState {
    match log.find(id).map(|block| &block.current().body) {
        Some(yardlog::record::body::Body::Task(task)) => task.state,
        _ => unreachable!("a task changed or left as it was is a task"),
    }
}
