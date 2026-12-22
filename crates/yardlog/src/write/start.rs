//! Starting an Assembly: the first write of a branch's Yard Log, which opens it as an Assembly's
//! on its line. The caller learns what only git and the machine know, such as the branch's head,
//! and passes it in.

use crate::actor::act::{Agent, Time};
use crate::input::{Input, Request};
use crate::log::YardLog;
use crate::record::assembly::{Assembly, Cycle};
use crate::record::body::{Stage, Status};
use crate::record::keys::{CycleKey, Handle};
use crate::record::line::Line;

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
    let mut log = YardLog::open(&start.branch, &start.base, start.at, start.agent.clone());
    let line = Line::greenfield();
    let name = (start.name.clone())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| start.branch.clone());
    log.root.assembly = Some(Box::new(Assembly::new(name, line.clone())));
    let inputs: Vec<Input> = line
        .stations
        .iter()
        .enumerate()
        .map(|(at, station)| Input {
            id: Handle::parse(station.id.as_str()).expect("a station id is an id"),
            stage: None,
            after: None,
            request: Request::Stage(Stage {
                title: station.title.clone(),
                goal: None,
                status: if at == 0 {
                    Status::Active
                } else {
                    Status::Planned
                },
                station: Some(station.id.clone()),
                checks: Vec::new(),
            }),
        })
        .collect();
    let context = Context {
        at: start.at,
        agent: start.agent.clone(),
        base: None,
        send: false,
    };
    let written = write(&mut log, &inputs, &context, &Reports::new())?;
    let act = log
        .root
        .acts
        .last()
        .cloned()
        .expect("the write recorded its Act");
    let first = line.stations[0].id.clone();
    let assembly = log.root.assembly.as_mut().expect("set above");
    assembly.cycles.push(Cycle {
        key: CycleKey::mint(),
        station: first,
        act,
        head: start.head.clone(),
        end: None,
    });
    Ok((log, written))
}
