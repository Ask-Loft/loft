//! `loft yard assembly back` (the Send an Assembly back Feature): the person, in the chat, sends
//! the Assembly back to a station before its own with a reason. The agent records the return for
//! the person, by git's `user.name` and `user.email`, with itself as the recorder and the channel
//! `terminal`: the cycle ends as sent back, a cycle starts at that station, and the gates from it
//! on read as unpassed. A station not before the Assembly's, and a missing reason, are refused.
//! The page records a return through [`record`] too, on the channel `page`, with no agent. A main
//! Assembly sent back to Intent or Specify then pauses its sub-assemblies at work (`main_returns`).

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::write::back::{Back, Unreturned};
use yardlog::{Actor, Agent, Channel, YardLog};

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Writer};
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::commands::main_returns::Reaching;
use crate::yard::commands::read::page_line;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-assembly-back/1";
pub const OUTCOME: &str = "returned";

#[derive(Args)]
pub struct BackArgs {
    /// The id of the station the person sends the Assembly back to, one before its own.
    #[arg(long, value_name = "STATION")]
    pub to: String,
    /// Why the person sends it back, in their words.
    #[arg(long, value_name = "TEXT")]
    pub reason: Option<String>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: BackArgs) -> Finished {
    let as_json = args.output.json();
    let returned = attempt(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, returned, |_, fields| {
        let back = &fields["return"];
        format!(
            "Sent the Assembly back from {} to {}: {}; {}",
            back["from"].as_str().unwrap_or_default(),
            back["to"].as_str().unwrap_or_default(),
            back["reason"].as_str().unwrap_or_default(),
            page_line(&fields["page"])
        )
    })
}

fn attempt(dir: &Path, args: BackArgs) -> Result<Value, Failure> {
    let caller = Caller::new(&args.writer.clone().into());
    let dir = &target(
        dir,
        args.writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(dir, args.beyond)?;
    let agent = caller.agent().clone();
    let recording = (Channel::Terminal, Some(agent.clone()));
    let fields = record(&branch, args.to, args.reason, recording)?;
    wrote(&agent, branch.tree(), crate::yard::now()?);
    Ok(fields)
}

/// Records the person's return of the Assembly to the station `to` with `reason`, by git's
/// `user.name` and `user.email`, on `channel`, with the agent that recorded it where one did: an
/// agent in the chat, or the page with none. Gives the result's fields.
pub fn record(
    branch: &Branch,
    to: String,
    reason: Option<String>,
    (channel, recorder): (Channel, Option<Agent>),
) -> Result<Value, Failure> {
    let (name, email) = branch.person()?;
    let at = crate::yard::now()?;
    let settler = Actor::Person {
        name: name.clone(),
        email: email.clone(),
    };
    let held = branch.open(at, || Ok(settler))?;
    branch.refuse_if_merged(&held)?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let since = log.root.revision;
        // Read under the lock, as a write's is: no version written meanwhile carries a later time
        // than the return, which starts a cycle and may write Build's tasks again.
        let back = Back {
            to,
            reason: reason.unwrap_or_default(),
            at: crate::yard::now().map_err(Unapplied::Failed)?,
            person: (name, email),
            channel,
            recorder,
        };
        // The cycle sent back ends with the commits made in it.
        let facts = branch.facts(Some(&log), None).map_err(Unapplied::Failed)?;
        let (key, revision) = yardlog::write::back::back(&mut log, &back, &facts)
            .map_err(|unreturned| Unapplied::Refused(refusal(&unreturned)))?;
        let fields = returned(&log, key);
        let reaching = Reaching::of(&log, since, branch.tree());
        Ok((log, (revision, fields, reaching)))
    })?;
    let (applied, reaching) = match applied {
        Ok((revision, fields, reaching)) => (Ok((revision, fields)), reaching),
        Err(error) => (Err(error), None),
    };
    let mut fields = branch.answer(applied)?;
    // A main sent back to Intent or Specify pauses its sub-assemblies at work.
    if let Some(reaching) = reaching {
        fields["subAssemblies"] = reaching.carry_out(branch);
    }
    Ok(fields)
}

/// The Assembly as the return leaves it, and the return `key` it recorded.
fn returned(log: &YardLog, key: yardlog::record::keys::ReturnKey) -> Value {
    let assembly = log.assembly().expect("only an Assembly is sent back");
    let back = (assembly.returns.iter())
        .find(|back| back.key == key)
        .expect("the return was recorded");
    json!({
        "assembly": {
            "key": log.root.key.to_string(),
            "short": log.root.key.short(),
            "station": back.to.as_str(),
        },
        "return": {
            "key": key.to_string(),
            "from": back.from.as_str(),
            "to": back.to.as_str(),
            "reason": back.reason,
        },
    })
}

fn refusal(unreturned: &Unreturned) -> Value {
    let kind = match unreturned {
        Unreturned::Closed => "closed",
        Unreturned::Plain => "plain",
        Unreturned::NoReason => "reason",
        Unreturned::First { .. }
        | Unreturned::NotBefore { .. }
        | Unreturned::SubAssembly { .. } => "station",
        Unreturned::Waiting { .. } => "waiting",
    };
    failure::error(kind, &unreturned.to_string())
}
