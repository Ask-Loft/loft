//! `loft yard assembly pause` and `loft yard assembly resume` (the Feature "Stop and resume an
//! Assembly"): the person, in the chat, pauses the Assembly where it stands, with an optional
//! reason, or resumes the pause they made. The agent records it for the person, by git's
//! `user.name` and `user.email`, with itself as the recorder and the channel `terminal`; a pause
//! keeps the branch's head commit. A pause or a resume of an Assembly that shipped or was dropped
//! is refused, saying the Assembly has ended, and records nothing. The page records both through
//! [`record`] too, on the channel `page`, with no agent recording them.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::write::pause::{Hold, Unheld};
use yardlog::{Actor, Agent, Channel, YardLog};

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Writer};
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::commands::answer::person;
use crate::yard::commands::read::page_line;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target, wrote};

#[derive(Args)]
pub struct PauseArgs {
    /// Why the person pauses it, in their words, where they said.
    #[arg(long, value_name = "TEXT")]
    pub reason: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Args)]
pub struct ResumeArgs {
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

/// Which of the two is recorded.
#[derive(Clone, Copy)]
pub enum Deed {
    Pause,
    Resume,
}

impl Deed {
    pub const fn schema(self) -> &'static str {
        match self {
            Self::Pause => "loft-yard-assembly-pause/1",
            Self::Resume => "loft-yard-assembly-resume/1",
        }
    }

    pub const fn outcome(self) -> &'static str {
        match self {
            Self::Pause => "paused",
            Self::Resume => "resumed",
        }
    }
}

pub fn pause(root: &Path, args: PauseArgs) -> Finished {
    let as_json = args.output.json();
    let held = attempt(root, Deed::Pause, args.reason, &args.writer, args.beyond);
    end(Deed::Pause, as_json, held)
}

pub fn resume(root: &Path, args: ResumeArgs) -> Finished {
    let as_json = args.output.json();
    let held = attempt(root, Deed::Resume, None, &args.writer, args.beyond);
    end(Deed::Resume, as_json, held)
}

fn end(deed: Deed, as_json: bool, held: Result<Value, Failure>) -> Finished {
    let done = held.map(|fields| (deed.outcome(), fields));
    failure::end(deed.schema(), as_json, done, move |_, fields| {
        let station = fields["assembly"]["station"].as_str().unwrap_or_default();
        let page = page_line(&fields["page"]);
        match deed {
            Deed::Pause => format!("Paused the Assembly at {station}; {page}"),
            Deed::Resume => format!("Resumed the Assembly at {station}; {page}"),
        }
    })
}

fn attempt(
    dir: &Path,
    deed: Deed,
    reason: Option<String>,
    writer: &Writer,
    beyond: Beyond,
) -> Result<Value, Failure> {
    let caller = Caller::new(&writer.clone().into());
    let dir = &target(
        dir,
        writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(dir, beyond)?;
    let agent = caller.agent().clone();
    let fields = record(
        &branch,
        deed,
        reason,
        (Channel::Terminal, Some(agent.clone())),
    )?;
    wrote(&agent, branch.tree(), crate::yard::now()?);
    Ok(fields)
}

/// Records `deed` for the person, by git's `user.name` and `user.email`, on `channel`, with the
/// agent that recorded it where one did: an agent in the chat, or the page with none. Gives the
/// result's fields.
pub fn record(
    branch: &Branch,
    deed: Deed,
    reason: Option<String>,
    (channel, recorder): (Channel, Option<Agent>),
) -> Result<Value, Failure> {
    let (name, email) = person(branch)?;
    let at = crate::yard::now()?;
    let settler = Actor::Person {
        name: name.clone(),
        email: email.clone(),
    };
    let opened = branch.open(at, || Ok(settler))?;
    // An Assembly whose base branch holds its Yard Log has shipped: it is neither paused nor
    // resumed, which the refusal says.
    let on_base = branch.merged(&opened)?;
    let hold = Hold {
        at,
        person: (name, email),
        channel,
        recorder,
        reason,
    };
    // A resume records the model of the agent that recorded it.
    let model = (hold.recorder.as_ref())
        .filter(|_| matches!(deed, Deed::Resume))
        .and_then(crate::yard::session::carry_on::model_of);
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let facts = branch
            .facts(Some(&log), model.clone())
            .map_err(Unapplied::Failed)?;
        let record = match deed {
            Deed::Pause => yardlog::write::pause::pause,
            Deed::Resume => yardlog::write::pause::resume,
        };
        let (key, revision) = record(&mut log, &hold, &facts, on_base)
            .map_err(|unheld| Unapplied::Refused(refusal(unheld)))?;
        let fields = held_fields(&log, key);
        Ok((log, (revision, fields)))
    })?;
    branch.answer(applied)
}

/// The Assembly as the pause or the resume leaves it, and the pause `key` it recorded or lifted.
fn held_fields(log: &YardLog, key: yardlog::record::keys::PauseKey) -> Value {
    let assembly = log.assembly().expect("only an Assembly is paused");
    let pause = (assembly.pauses.iter())
        .find(|pause| pause.key == key)
        .expect("the pause was recorded");
    let station = assembly
        .current()
        .map_or_else(String::new, |cycle| cycle.station.to_string());
    let mut held = json!({ "key": key.to_string() });
    if let Some(reason) = &pause.reason {
        held["reason"] = json!(reason);
    }
    if let Some(head) = &pause.head {
        held["head"] = json!(head);
    }
    json!({
        "assembly": {
            "key": log.root.key.to_string(),
            "short": log.root.key.short(),
            "station": station,
        },
        "pause": held,
    })
}

fn refusal(unheld: Unheld) -> Value {
    let kind = match unheld {
        Unheld::Closed => "closed",
        Unheld::Plain => "plain",
        Unheld::Ended(_) => "ended",
        Unheld::Paused => "paused",
        Unheld::NotPaused => "unpaused",
        Unheld::HeldByMain => "main",
    };
    failure::error(kind, &unheld.to_string())
}
