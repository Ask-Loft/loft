//! Starting an Assembly: the first write of a branch's Yard Log, which opens it as an Assembly's
//! on its line. The caller learns what only git and the machine know, such as the branch's head,
//! and passes it in.

use std::cmp::Ordering;

use crate::actor::act::{Act, Actor, Agent, Time};
use crate::input::{Input, Request};
use crate::log::YardLog;
use crate::record::assembly::{Assembly, Cycle, CycleEnd, Ending};
use crate::record::body::{Stage, Status};
use crate::record::keys::{CycleKey, Handle};
use crate::record::line::{Line, StationId};

use super::{Context, Refusal, Reports, Written, write};

/// What starting an Assembly is given.
#[derive(Debug, Clone)]
pub struct Start {
    pub branch: String,
    pub base: String,
    /// The Assembly's name; the branch's where none is given, or only blanks.
    pub name: Option<String>,
    pub at: Time,
    pub agent: Agent,
    /// The branch's head commit.
    pub head: Option<String>,
}

/// Opens a branch's Yard Log as an Assembly's, on the line `greenfield`: one stage for each of
/// its stations, the first made active by the starting agent, and the first cycle, at the first
/// station, started with the start. Gives Yard Log and what its first write wrote.
///
/// # Errors
///
/// The stages of the line do not write, which a well-formed line never causes.
pub fn start(start: &Start) -> Result<(YardLog, Written), Refusal> {
    let first = Line::greenfield().stations[0].id.clone();
    opened(start, &[first], None, Vec::new())
}

/// Opens Yard Log as [`start`] does, with a cycle at each of `stations` in turn, each but the last
/// ended as `ending` says, and the blocks `more` written in the same first write: the stage of the
/// last station is made active and those of the stations before it done. Every cycle and every
/// ending takes the first write's Act, and the line's rules see the cycles as the write is
/// checked.
pub(super) fn opened(
    start: &Start,
    stations: &[StationId],
    ending: Option<&Ending>,
    more: Vec<Input>,
) -> Result<(YardLog, Written), Refusal> {
    let mut log = YardLog::open(&start.branch, &start.base, start.at, start.agent.clone());
    let line = Line::greenfield();
    let name = (start.name.clone())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| start.branch.clone());
    let mut assembly = Assembly::new(name, line.clone());
    // The Act the first write records, which the cycles take once it has.
    let act = Act {
        at: start.at,
        revision: log.root.revision + 1,
        actor: Actor::Agent(start.agent.clone()),
    };
    let last = stations.len().saturating_sub(1);
    for (at, station) in stations.iter().enumerate() {
        let end = ending.filter(|_| at < last).map(|how| CycleEnd {
            act: act.clone(),
            how: how.clone(),
            head: start.head.clone(),
            commits: Vec::new(),
        });
        assembly.cycles.push(Cycle {
            key: CycleKey::mint(),
            station: station.clone(),
            act: act.clone(),
            head: start.head.clone(),
            end,
        });
    }
    log.root.assembly = Some(Box::new(assembly));
    let active = (stations.last()).and_then(|station| line.station(station));
    let mut inputs = stages(&line, active.map_or(0, |(at, _)| at));
    inputs.extend(more);
    let context = Context {
        at: start.at,
        agent: start.agent.clone(),
        base: None,
        send: false,
    };
    let written = write(&mut log, &inputs, &context, &Reports::new())?;
    let recorded = (log.root.acts.last())
        .cloned()
        .expect("the write recorded its Act");
    let assembly = log.root.assembly.as_mut().expect("set above");
    for cycle in &mut assembly.cycles {
        cycle.act.clone_from(&recorded);
        if let Some(end) = &mut cycle.end {
            end.act.clone_from(&recorded);
        }
    }
    Ok((log, written))
}

/// One stage for each station of `line`: the one at `active` active, those before it done and
/// those after it planned.
fn stages(line: &Line, active: usize) -> Vec<Input> {
    (line.stations.iter().enumerate())
        .map(|(at, station)| Input {
            id: Handle::parse(station.id.as_str()).expect("a station id is an id"),
            stage: None,
            after: None,
            request: Request::Stage(Stage {
                title: station.title.clone(),
                goal: None,
                status: match at.cmp(&active) {
                    Ordering::Less => Status::Done,
                    Ordering::Equal => Status::Active,
                    Ordering::Greater => Status::Planned,
                },
                station: Some(station.id.clone()),
                checks: Vec::new(),
            }),
        })
        .collect()
}
