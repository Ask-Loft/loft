//! `loft yard answer` (the Record an answer given in the terminal Feature): the person's answers
//! and decisions given in the agent host's own dialog, recorded with the person's Act and the
//! channel `terminal`, all at one revision. A block answered or decided first elsewhere keeps
//! that answer, and the later one is refused and named; a block in no open submission refuses
//! the whole run. Answers that send a main Assembly back to Intent or Specify, or pass its gate
//! spec approved again, then reach its sub-assemblies at work (`main_returns`). While a move of
//! the base that touches the Assembly waits on the person, their answers pass no gate (the
//! Feature "Follow the base"). The person's comments on a block that waits, which answer nothing,
//! are recorded beside the answers (`comment`).

pub mod answer_input;
pub mod comment;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use yardlog::query::{self, State};
use yardlog::write::respond::{Answered, Answering, Reply};
use yardlog::{Actor, BlockKey, Channel, Handle, Key, YardLog};

use super::change::refusal;
use crate::finish::Finished;
use crate::json;
use crate::out::outln;
use crate::yard::args::AnswerArgs;
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::{Caller, Continuations};
use crate::yard::commands::main_returns::Reaching;
use crate::yard::commands::read::base_facts::{self, Learn};
use crate::yard::failure::{self, Failure};
use crate::yard::session::plan_end;
use crate::yard::working_tree::{Follows, sent_to, target};
use answer_input::Named;

pub const SCHEMA: &str = "loft-yard-answer/1";
pub const OUTCOME: &str = "answered";
/// Some answers were recorded, and others refused as answered elsewhere first.
pub const PARTLY: &str = "answered elsewhere";

pub fn run(root: &Path, args: AnswerArgs) -> Finished {
    let as_json = args.output.json();
    match attempt(root, args) {
        Ok(Recorded {
            fields,
            errors,
            plan_ends,
        }) => {
            let outcome = if errors.is_empty() { OUTCOME } else { PARTLY };
            let code = if errors.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
            let finished = Finished::with(code, outcome, &errors);
            if as_json {
                json::print(&json::result(SCHEMA, outcome, fields, errors));
            } else {
                outln!("Recorded the answers at revision {}", fields["revision"]);
            }
            // Posted once the answer is reported, so that a slow page server cannot delay the report.
            if !plan_ends.is_empty() {
                crate::yard::page::post::to_running(&Value::Array(plan_ends));
            }
            finished
        }
        Err(failure) => failure.finish(SCHEMA, as_json),
    }
}

fn attempt(dir: &Path, args: AnswerArgs) -> Result<Recorded, Failure> {
    let caller = Caller::new(&args.writer.clone().into());
    let named = answer_input::read(&crate::yard::input::json(&args.input)?)?;
    let dir = match &args.writer.tree {
        Some(tree) => target(dir, Some(tree), caller.agent.as_ref(), Follows::Directory)?,
        None => sent_to(dir, caller.agent(), |log| replies(log, &named).is_ok())?,
    };
    let branch = Branch::locate(&dir, args.beyond)?;
    record(&branch, &named, Channel::Terminal)
}

/// What recording the person's answers gave.
pub struct Recorded {
    /// The result's fields.
    pub fields: Value,
    /// An error for each block answered or decided elsewhere first.
    pub errors: Vec<Value>,
    /// The `plan.approved` event of each session whose plan in plan mode the answers approved.
    pub plan_ends: Vec<Value>,
}

/// Records the person's answers and decisions `named` in the branch's Yard Log, given on
/// `channel`.
pub fn record(branch: &Branch, named: &[Named], channel: Channel) -> Result<Recorded, Failure> {
    let (name, email) = branch.person()?;
    let at = crate::yard::now()?;
    // Read before Yard Log's lock is taken; an unreadable file only leaves continuations unknown.
    let continuations = Continuations::read(yardlog_store::home::Home::from_env().as_ref()).ok();
    let settler = Actor::Person {
        name: name.clone(),
        email: email.clone(),
    };
    let held = branch.open(at, || Ok(settler))?;
    branch.refuse_if_merged(&held)?;
    // A move of the base that waits on the person passes no gate.
    let learn = Learn {
        moving: true,
        ..Learn::default()
    };
    let base = base_facts::learned(branch, &held, &learn);
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let since = log.root.revision;
        // Read under the lock, as a write's is: no version written meanwhile carries a later time
        // than the Act that may start a cycle and write Build's tasks again.
        let at = crate::yard::now().map_err(Unapplied::Failed)?;
        let who = Answering {
            at,
            name,
            email,
            channel,
        };
        let replies = replies(&log, named).map_err(Unapplied::Refused)?;
        // An approval that passes a gate ends the cycle with the commits made in it.
        let facts = branch.facts_with(&log, base).map_err(Unapplied::Failed)?;
        let answered = yardlog::write::respond::answer_with(&mut log, &replies, &who, &facts)
            .map_err(|refused| Unapplied::Refused(refusal(&refused)))?;
        let (fields, errors) = answered_fields(&log, &answered);
        let plan_ends = plan_end::events(
            &log,
            (&replies, &answered),
            continuations.as_ref(),
            at,
            branch.tree(),
        );
        let recorded = Recorded {
            fields,
            errors,
            plan_ends,
        };
        let reaching = Reaching::of(&log, since, branch);
        Ok((log, (recorded, reaching)))
    })?;
    match applied {
        Ok((mut recorded, reaching)) => {
            let revision = recorded.fields["revision"].as_u64().unwrap_or_default();
            let mut located = branch.fields(revision);
            if let (Some(all), Some(own)) =
                (located.as_object_mut(), recorded.fields.as_object_mut())
            {
                all.append(own);
            }
            // A main sent back to Intent or Specify pauses its sub-assemblies at work, and its spec
            // diff approved again resumes them.
            if let Some(reaching) = reaching {
                located["subAssemblies"] = reaching.carry_out(branch);
            }
            recorded.fields = located;
            Ok(recorded)
        }
        Err(error) => Err(branch.refused(&branch.store.read()?, vec![error])),
    }
}

/// The block a host names by its id or its key, where Yard Log holds it.
fn block_named(log: &YardLog, name: &str) -> Option<BlockKey> {
    if let Ok(key) = Key::parse(name) {
        let key = BlockKey::new(key);
        return log.block(key).map(|_| key);
    }
    let id = Handle::parse(name).ok()?;
    log.find(&id).map(|block| block.key)
}

/// The replies, each to a block of a submission sent and not withdrawn: a block of one already
/// answered goes on, to be refused as answered elsewhere.
fn replies(log: &YardLog, named: &[Named]) -> Result<Vec<Reply>, Value> {
    let asked: Vec<BlockKey> = log
        .root
        .submissions
        .iter()
        .filter(|submission| query::state_of(log, submission) != State::Withdrawn)
        .flat_map(|submission| submission.blocks.iter().copied())
        .collect();
    named
        .iter()
        .map(|named| {
            let block = block_named(log, &named.block)
                .filter(|key| asked.contains(key))
                .ok_or_else(|| {
                    let message = format!("block `{}` is in no open submission", named.block);
                    failure::error("not-asked", &message)
                })?;
            Ok(Reply {
                block,
                given: named.given.clone(),
            })
        })
        .collect()
}

/// What the run recorded, and an error for each block answered or decided elsewhere first.
fn answered_fields(log: &YardLog, answered: &Answered) -> (Value, Vec<Value>) {
    let id = |key: BlockKey| {
        log.block(key)
            .map_or_else(String::new, |(_, block)| block.id.to_string())
    };
    let recorded: Vec<Value> = answered
        .recorded
        .iter()
        .map(|key| json!({ "key": key.to_string(), "id": id(*key) }))
        .collect();
    let elsewhere: Vec<Value> = answered
        .elsewhere
        .iter()
        .map(|(key, channel)| {
            json!({ "key": key.to_string(), "id": id(*key), "channel": channel.as_str() })
        })
        .collect();
    let errors = answered
        .elsewhere
        .iter()
        .map(|(key, channel)| {
            let message = format!(
                "block `{}` was answered first on the {}; its answer is kept",
                id(*key),
                channel.as_str()
            );
            failure::error("answered-elsewhere", &message)
        })
        .collect();
    let completed: Vec<String> = answered.completed.iter().map(ToString::to_string).collect();
    let fields = json!({
        "revision": answered.revision,
        "recorded": recorded,
        "elsewhere": elsewhere,
        "completed": completed,
    });
    (fields, errors)
}
