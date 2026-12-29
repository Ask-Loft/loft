//! Sending an Assembly back (the Feature "Send an Assembly back"): the person, on the page or in
//! the chat through an agent that records it for them, sends the Assembly to a station before its
//! own with a reason. It is a return, the same Assembly in a new cycle: nothing is deleted, and
//! the gates from that station on read as unpassed until the person approves their blocks again.
//! A sub-assembly goes back no further than Build (the Feature "Start a sub-assembly"), save where
//! Yard Client sends it back to Specify itself.

use super::Facts;
use super::rules::words;
use crate::actor::act::{Actor, Agent, Channel, Time};
use crate::assembly::returns;
use crate::log::YardLog;
use crate::query;
use crate::record::assembly::{Deed, Return};
use crate::record::keys::ReturnKey;
use crate::record::line::StationId;

/// What sending an Assembly back is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    /// The id of the station it goes back to, as the person named it.
    pub to: String,
    pub reason: String,
    pub at: Time,
    /// The person, by name and email.
    pub person: (String, String),
    pub channel: Channel,
    /// The agent that recorded it for the person, where the person asked in the chat.
    pub recorder: Option<Agent>,
}

/// Why a return was refused; a refused return records nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unreturned {
    #[error("Yard Log is closed")]
    Closed,
    #[error("only an Assembly is sent back, and this Yard Log is plain")]
    Plain,
    #[error("a return gives the person's reason: say why the Assembly goes back")]
    NoReason,
    #[error("the Assembly is at `{at}`, its first station, and no station lies before it")]
    First { at: StationId },
    #[error("a return names a station before the Assembly's, `{at}`: {before}")]
    NotBefore { at: StationId, before: String },
    #[error(
        "the Assembly leaves its station once no block waits on the person: answer or decide \
         {blocks} first"
    )]
    Waiting { blocks: String },
    #[error(
        "a sub-assembly is not sent back to `{to}`: its intent and its spec diff change in its \
         main Assembly, so it goes back no further than Build; send the main Assembly back \
         instead"
    )]
    SubAssembly { to: StationId },
}

/// Sends the Assembly whose Yard Log is `log` back as `back` says, and gives the return's key and
/// Yard Log's revision.
///
/// # Errors
///
/// Yard Log is closed or plain, the return gives no reason, the station it names is not before
/// the Assembly's, or is Order or Specify of a sub-assembly, or a block waits on the person.
pub fn back(log: &mut YardLog, back: &Back, facts: &Facts) -> Result<(ReturnKey, u64), Unreturned> {
    send(log, back, facts, false)
}

/// Sends a sub-assembly back as [`back()`] does, where Yard Client makes the return itself because
/// its main's revised spec diff changed the sub-assembly's part: it may send it back to Specify.
///
/// # Errors
///
/// As [`back()`], save that Specify is not refused.
pub fn back_by_yard(
    log: &mut YardLog,
    back: &Back,
    facts: &Facts,
) -> Result<(ReturnKey, u64), Unreturned> {
    send(log, back, facts, true)
}

fn send(
    log: &mut YardLog,
    back: &Back,
    facts: &Facts,
    by_yard: bool,
) -> Result<(ReturnKey, u64), Unreturned> {
    if log.is_closed() {
        return Err(Unreturned::Closed);
    }
    let assembly = log.assembly().ok_or(Unreturned::Plain)?;
    let current = assembly.current().ok_or(Unreturned::Plain)?;
    let line = &assembly.line;
    let at = line.station(&current.station).map_or(0, |(at, _)| at);
    let named = StationId::parse(&back.to)
        .ok()
        .and_then(|to| line.station(&to))
        .filter(|(named, _)| *named < at);
    if let Some((named, to)) = named
        && returns::kept_from(log, named, by_yard)
    {
        return Err(Unreturned::SubAssembly { to: to.id.clone() });
    }
    let Some((_, to)) = named else {
        let before = &line.stations[..at];
        let at = current.station.clone();
        return Err(if before.is_empty() {
            Unreturned::First { at }
        } else {
            Unreturned::NotBefore {
                at,
                before: words(before),
            }
        });
    };
    if back.reason.trim().is_empty() {
        return Err(Unreturned::NoReason);
    }
    if let Some(blocks) = query::waiting_ids(log) {
        return Err(Unreturned::Waiting { blocks });
    }
    let to = to.id.clone();
    let from = current.station.clone();
    let (name, email) = back.person.clone();
    let act = super::act(log, back.at, Actor::Person { name, email });
    let key = ReturnKey::mint();
    let ret = Return {
        key,
        deed: Deed {
            act: act.clone(),
            channel: Some(back.channel),
            recorder: back.recorder.clone(),
        },
        from,
        to,
        reason: back.reason.clone(),
        rejections: Vec::new(),
        issues: Vec::new(),
        gaps: Vec::new(),
    };
    let assembly = log.root.assembly.as_deref_mut().expect("checked above");
    crate::assembly::advance::send_back(assembly, ret, &act, facts);
    crate::assembly::advance::write_again_into_build(log);
    Ok((key, log.root.revision))
}
