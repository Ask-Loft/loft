//! `loft yard assembly brief` (the Feature "Start each station from its inputs"): the brief of the
//! station the branch's Assembly stands at, for the cycle it is in. It gives what the station
//! takes from the stations before it, and nothing else of them (`inputs`), and what the person
//! sent the station (`returned`): a cycle a return started adds the person's prompt for the
//! stage, every station's brief gives each open issue the person answered with it, and a
//! station's first cycle after a return to an earlier one gives each rejection given with it
//! that named the station. It ends with what the station is reminded of (`reminders`). A host's
//! adapter starts the station's conversation from it, and learns
//! from `workedEarlier` whether the asking session's conversation may still hold earlier
//! stations' work. A plain Yard Log, a branch with none and a shipped or dropped Assembly give no
//! brief, with the outcome `none`. It reads Yard Log and writes nothing.

mod inputs;
mod points;
mod reminders;
mod returned;

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::assembly::standing::{State, standing};
use yardlog::assembly::{answered, titles};
use yardlog::record::assembly::{Assembly, Cycle};
use yardlog::record::line::Station;
use yardlog::{Actor, Agent, YardLog};
use yardlog_store::Held;

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Runner};
use crate::yard::branch::{Branch, log_of};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target};

pub const SCHEMA: &str = "loft-yard-assembly-brief/2";
const BRIEFED: &str = "briefed";
const NONE: &str = "none";
const PLAIN: &str = "The branch's Yard Log is a plain one, so no brief";

#[derive(Args)]
pub struct BriefArgs {
    #[command(flatten)]
    pub agent: Runner,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: BriefArgs) -> Finished {
    let as_json = args.output.json();
    failure::end(SCHEMA, as_json, attempt(root, args), |outcome, fields| {
        let said = if outcome == BRIEFED { "text" } else { "note" };
        fields[said].as_str().unwrap_or_default().to_owned()
    })
}

/// The brief of the Assembly on the branch the agent's working tree, or `dir`, is on.
fn attempt(dir: &Path, args: BriefArgs) -> Result<(&'static str, Value), Failure> {
    let caller = Caller::new(&args.agent);
    let dir = target(
        dir,
        args.agent.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(&dir, args.beyond)?;
    let mut fields = branch.located();
    if let Some(object) = fields.as_object_mut() {
        object.remove("commonDir");
    }
    let held = branch.store.read()?;
    // A plain Yard Log, as nearly every turn's end meets, is told apart before git is asked.
    if log_of(&held).is_some_and(|log| log.assembly().is_none()) {
        return Ok(none(fields, PLAIN));
    }
    let on_base = branch.merged(&held)?;
    let log = match held {
        Held::Log(log) => *log,
        // Yard Log of a newer format is briefed from what this `loft` can read of it.
        Held::Newer(_) => match branch.store.read_partial()? {
            Some(partial) => partial.log,
            None => return Ok(none(fields, "The branch has no Yard Log, so no brief")),
        },
        Held::Absent => return Ok(none(fields, "The branch has no Yard Log, so no brief")),
    };
    let Some(standing) = standing(&log, on_base) else {
        return Ok(none(fields, PLAIN));
    };
    let (Some(cycle), State::AtWork | State::WaitsOnYou | State::Paused) =
        (standing.cycle, standing.state)
    else {
        let said = format!("The Assembly is {}, so no brief", standing.state.as_str());
        return Ok(none(fields, &said));
    };
    let assembly = standing.assembly;
    let Some((_, station)) = assembly.line.station(&cycle.station) else {
        return Ok(none(
            fields,
            "The Assembly stands at no station of its line",
        ));
    };
    briefed(
        (&log, &branch),
        &dir,
        assembly,
        (cycle, station),
        &mut fields,
    );
    fields["workedEarlier"] = json!(worked_earlier(&log, cycle, caller.agent.as_ref()));
    Ok((BRIEFED, fields))
}

/// Whether `agent`'s session recorded anything in `log` before `cycle` started: work at an
/// earlier station that its conversation may still hold, as when the whole of Intent ran in the
/// session's first turn. Any agent of the session counts, its subagents too.
fn worked_earlier(log: &YardLog, cycle: &Cycle, agent: Option<&Agent>) -> bool {
    let Some(asking) = agent else { return false };
    log.root.acts.iter().any(|act| {
        act.revision < cycle.act.revision
            && matches!(&act.actor, Actor::Agent(by)
                if by.host == asking.host && by.session == asking.session)
    })
}

/// `fields` with the outcome `none` and the `note` that says why.
fn none(mut fields: Value, note: &str) -> (&'static str, Value) {
    fields["note"] = json!(note);
    (NONE, fields)
}

/// Puts into `fields` the brief of `station`, where the Assembly in the directory `tree` whose
/// Yard Log is `log`, on `branch`, is in `cycle`.
fn briefed(
    (log, branch): (&YardLog, &Branch),
    tree: &Path,
    assembly: &Assembly,
    (cycle, station): (&Cycle, &Station),
    fields: &mut Value,
) {
    let number = number_of(assembly, cycle);
    fields["assembly"] = json!({
        "key": log.root.key.to_string(),
        "short": log.root.key.short(),
        "name": assembly.name,
    });
    fields["station"] = json!({ "id": station.id.as_str(), "title": titles::of_station(station) });
    fields["cycle"] = json!({ "key": cycle.key.to_string(), "number": number });
    let mut text = vec![
        format!(
            "# {}, cycle {number}, of the Assembly {} ({})",
            titles::of_station(station),
            assembly.name,
            log.root.key.short()
        ),
        format!(
            "You start {} from this brief: what it takes from the stations before it. Yard Log \
             keeps the rest. Read Yard Log for your working stage before you work, and read \
             earlier stations there only where your work needs them.",
            titles::of_station(station)
        ),
    ];
    text.extend(returned::sections(log, assembly, (cycle, station), fields));
    text.extend(inputs::of(log, assembly, station, (tree, branch)));
    let main = answered::asked(log).is_some_and(|intent| !intent.split.is_empty());
    text.push(reminders::of(station, main));
    fields["text"] = json!(text.join("\n\n"));
}

/// The number of `cycle` among its station's cycles, from 1, in the order they started.
fn number_of(assembly: &Assembly, cycle: &Cycle) -> usize {
    (assembly.cycles_in_order().into_iter())
        .filter(|each| each.station == cycle.station)
        .position(|each| each.key == cycle.key)
        .unwrap_or(0)
        + 1
}
