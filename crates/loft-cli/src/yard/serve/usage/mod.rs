//! `loft yard usage` (the Record an outside run's tokens Feature): the tokens of a run that no
//! Loft hook saw, such as a reviewer a script started, counted into its session's totals toward
//! the stage of the task it is recorded by, and the run as one turn of its session's main agent.
//! Each request becomes a model request's event that names the task, so that the page server's
//! own rule counts it toward the task's stage as the main agent's of the run's session: posted
//! to the page server while one runs, else recorded as the page server records it, under its
//! lock. Yard Log itself is written only as any command opens it: settled where a merge left it
//! unsettled, and with the merge its base branch shows recorded in an Assembly's own worktree.

mod document;
mod record;

use std::cmp::Ordering;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::{Actor, Agent, YardLog};
use yardlog_store::Held;
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::yard::args::UsageArgs;
use crate::yard::branch::{self, Branch};
use crate::yard::commands::answer;
use crate::yard::failure::{self, Failure};
use crate::yard::{input, now, page, working_tree};

use super::discovery;
use document::Run;

pub const SCHEMA: &str = "loft-yard-usage/1";
const OUTCOME: &str = "recorded";
const RESTART: &str = "restart it with this `loft` (`loft yard serve`)";

pub fn run(root: &Path, args: &UsageArgs) -> Finished {
    let as_json = args.output.json();
    let done = attempt(root, args);
    failure::end(SCHEMA, as_json, done, |_, fields| {
        let text = |name: &str| fields[name].as_str().unwrap_or_default().to_owned();
        format!(
            "Recorded {} request(s) of session {} for task `{}` toward {} ({})",
            fields["counted"],
            text("session"),
            text("task"),
            fields["stage"]
                .as_str()
                .map_or_else(|| "no stage".to_owned(), |stage| format!("stage `{stage}`")),
            text("recorded")
        )
    })
}

fn attempt(dir: &Path, args: &UsageArgs) -> Result<(&'static str, Value), Failure> {
    let document = input::json(&args.input)?;
    let branch = Branch::locate(args.tree.as_deref().unwrap_or(dir), args.beyond.clone())?;
    let unsettled = branch.store.read()?;
    let run = document::read(&document).map_err(|error| branch.refused(&unsettled, vec![error]))?;
    // Yard Log is read settled, as every command reads it after a merge; the person settles it,
    // as for a read that names no agent. A malformed document was refused before, settling none.
    let held = branch.open(now()?, || person(&branch))?;
    let stage = stage_of(&branch, &held, &run)?;
    let home = Home::from_env().ok_or_else(Failure::no_home)?;
    in_its_tree(&branch, &held, &home, &run)?;
    let events = record::events(&run, branch.tree());
    // A page server of an older `loft` cannot say which events it held before, and is refused
    // once it answers, before any request is posted to it. Under the lock, Yard Log is read again, since its task
    // may have changed while the command waited.
    let check = |server: Option<&page::Running>| match server {
        Some(running) if discovery::against_ours(&running.version) == Ordering::Less => {
            Err(branch.refused(&held, vec![older(&running.version)]))
        }
        Some(_) => Ok(()),
        None => {
            let now_held = branch.store.read()?;
            match stage_of(&branch, &now_held, &run)? {
                again if again == stage => Ok(()),
                again => Err(branch.refused(&now_held, vec![moved(&run, &again)])),
            }
        }
    };
    let (recorded, answer) = record::record(&home, &events, check)?;
    let mut kept =
        record::kept(&answer, &events).map_err(|error| branch.refused(&held, vec![error]))?;
    // The page server names the stage it counted the requests toward, which a move of the task
    // while the command ran makes another than the one read; a stage made since is read anew.
    let now_held = branch.store.read().ok();
    let log = match now_held.as_ref().unwrap_or(&held) {
        Held::Log(log) => Some(log),
        _ => None,
    };
    let id_of = |key: &str| log.map_or_else(|| key.to_owned(), |log| stage_id(log, key));
    let (stage, moved) = record::counted_toward(&stage, &kept.stages, id_of, run.task.as_str());
    kept.warnings.extend(moved);
    let mut fields = branch.fields(branch::revision_of(&held));
    fields["session"] = json!(run.session);
    fields["host"] = json!(run.host);
    fields["task"] = json!(run.task.as_str());
    fields["stage"] = json!(stage);
    fields["counted"] = json!(kept.counted);
    fields["recorded"] = json!(recorded);
    if !kept.warnings.is_empty() {
        fields["warnings"] = json!(kept.warnings);
    }
    if !kept.errors.is_empty() {
        return Err(Failure::Partial {
            outcome: "partial",
            fields,
            errors: kept.errors,
        });
    }
    Ok((OUTCOME, fields))
}

/// The person, who settles Yard Log where a merge left it unsettled.
fn person(branch: &Branch) -> Result<Actor, Failure> {
    let (name, email) = answer::person(branch)?;
    Ok(Actor::Person { name, email })
}

/// The error of a page server of an older `loft`, of `version`.
fn older(version: &str) -> Value {
    let message = format!(
        "the page server that runs is of an older `loft` ({version}), which cannot say which \
         requests it held before: {RESTART}"
    );
    failure::error("page-server", &message)
}

/// The error of a task whose stage changed while the command waited for the lock.
fn moved(run: &Run, stage: &str) -> Value {
    let message = format!(
        "the task `{}` moved to stage `{stage}` while the command waited, and counts there now",
        run.task.as_str()
    );
    failure::error("task", &message)
}

/// The id of the stage the run's requests count toward: that of its task, which Yard Log must
/// hold, open, assigned to the run's session.
fn stage_of(branch: &Branch, held: &Held, run: &Run) -> Result<String, Failure> {
    let refused =
        |kind: &str, message: &str| branch.refused(held, vec![failure::error(kind, message)]);
    let log = match held {
        Held::Log(log) => log,
        Held::Absent => return Err(branch.refused(held, vec![branch::absent()])),
        Held::Newer(_) => {
            let message = "Yard Log is of a newer format than this `loft` reads: upgrade `loft`";
            return Err(refused("newer", message));
        }
    };
    if log.is_closed() {
        return Err(refused(
            "closed",
            "Yard Log is closed, and counts no request",
        ));
    }
    branch.refuse_if_merged(held)?;
    let task = run.task.as_str();
    if log.find(&run.task).is_none() {
        return Err(refused("task", &format!("Yard Log holds no task `{task}`")));
    }
    let agent = Agent::main_in(&run.host, &run.session);
    let Some(stage) = yardlog::stages::own_stage(log, &agent, Some(task)) else {
        let message = format!(
            "the task `{task}` is not assigned to the session {} of {}",
            run.session, run.host
        );
        return Err(refused("task", &message));
    };
    Ok(stage_id(log, &stage.to_string()))
}

/// Refuses a run whose session works in another tree than the branch's, where the page server
/// would count its requests.
fn in_its_tree(branch: &Branch, held: &Held, home: &Home, run: &Run) -> Result<(), Failure> {
    let agent = Agent::main_in(&run.host, &run.session);
    let working = working_tree::resolve(Some(home), &agent, branch.tree())?;
    let same = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    if same(&working) == same(branch.tree()) {
        return Ok(());
    }
    let message = format!(
        "the session {} of {} works in {}, not in this tree, and its requests would count there",
        run.session,
        run.host,
        working.display()
    );
    Err(branch.refused(held, vec![failure::error("tree", &message)]))
}

/// A stage's id, by its key.
fn stage_id(log: &YardLog, key: &str) -> String {
    log.blocks()
        .find(|block| block.key.to_string() == key)
        .map_or_else(|| key.to_owned(), |block| block.id.as_str().to_owned())
}
