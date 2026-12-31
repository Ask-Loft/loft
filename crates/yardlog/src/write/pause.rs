//! Pausing and resuming an Assembly (the Feature "Stop and resume an Assembly"): the person, on
//! the page or in the chat through an agent that records it for them, stops the Assembly where it
//! stands, with an optional reason, and later resumes it. A pause keeps the station and the cycle
//! and undoes nothing; an Assembly that shipped or was dropped is neither paused nor resumed. An
//! interruption, every agent of an Assembly at work gone unheard, is read and not written; the
//! first agent heard on the Assembly again records it, with its start, its end and its session, or
//! the record of the Assembly's merge or drop does, where that ended it ([`super::ship`]).

use super::Facts;
use crate::actor::act::{Act, Actor, Agent, Channel, Time};
use crate::assembly::standing::{State, standing};
use crate::log::YardLog;
use crate::record::assembly::{Cause, Deed, Pause, Resume};
use crate::record::keys::PauseKey;

/// What a pause or a resume by the person is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub at: Time,
    /// The person, by name and email.
    pub person: (String, String),
    pub channel: Channel,
    /// The agent that recorded it for the person, where the person asked in the chat.
    pub recorder: Option<Agent>,
    /// Why the person paused it, where they said; a resume gives none.
    pub reason: Option<String>,
}

/// Why a pause or a resume was refused; a refused one records nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unheld {
    #[error("Yard Log is closed")]
    Closed,
    #[error("only an Assembly is paused or resumed, and this Yard Log is plain")]
    Plain,
    #[error("the Assembly has ended: it is {}, and is neither paused nor resumed", .0.as_str())]
    Ended(State),
    #[error("the Assembly is already paused: resume it first")]
    Paused,
    #[error(
        "the Assembly is not paused by the person; an Assembly paused by an interruption resumes \
         once a session carries on with it"
    )]
    NotPaused,
}

/// An interruption that ended: when the last of the Assembly's agents was last heard, when an
/// agent was heard on it again, and that agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub since: Time,
    pub at: Time,
    pub agent: Agent,
}

/// The Assembly whose Yard Log is `log`, where it may be paused or resumed: open, an Assembly,
/// and neither shipped nor dropped. `on_base` says whether its base branch holds its Yard Log.
fn holdable(log: &YardLog, on_base: bool) -> Result<(), Unheld> {
    let standing = standing(log, on_base).ok_or(Unheld::Plain)?;
    if matches!(standing.state, State::Shipped | State::Dropped) {
        return Err(Unheld::Ended(standing.state));
    }
    if log.is_closed() {
        return Err(Unheld::Closed);
    }
    Ok(())
}

/// The person's Deed that `hold` records, with Yard Log's next Act.
fn deed(log: &mut YardLog, hold: &Hold) -> Deed {
    let (name, email) = hold.person.clone();
    Deed {
        act: super::act(log, hold.at, Actor::Person { name, email }),
        channel: Some(hold.channel),
        recorder: hold.recorder.clone(),
    }
}

/// Pauses the Assembly whose Yard Log is `log` as `hold` says, at the branch's head `facts`
/// gives, and gives the pause's key and Yard Log's revision.
///
/// # Errors
///
/// Yard Log is closed or plain, the Assembly has ended, or it is paused already.
pub fn pause(
    log: &mut YardLog,
    hold: &Hold,
    facts: &Facts,
    on_base: bool,
) -> Result<(PauseKey, u64), Unheld> {
    holdable(log, on_base)?;
    if open_pause(log).is_some() {
        return Err(Unheld::Paused);
    }
    let key = PauseKey::mint();
    let pause = Pause {
        key,
        cause: Cause::Person,
        deed: deed(log, hold),
        since: None,
        reason: hold
            .reason
            .clone()
            .filter(|reason| !reason.trim().is_empty()),
        head: facts.head.clone(),
        resumed: None,
    };
    assembly_mut(log).pauses.push(pause);
    Ok((key, log.root.revision))
}

/// Resumes the Assembly whose Yard Log is `log` as `hold` says, with the model `facts` gives of
/// the agent that recorded it, and gives the key of the pause it lifts and Yard Log's revision.
///
/// # Errors
///
/// Yard Log is closed or plain, the Assembly has ended, or the person did not pause it.
pub fn resume(
    log: &mut YardLog,
    hold: &Hold,
    facts: &Facts,
    on_base: bool,
) -> Result<(PauseKey, u64), Unheld> {
    holdable(log, on_base)?;
    let key = open_pause(log).ok_or(Unheld::NotPaused)?;
    let resumed = Resume {
        deed: deed(log, hold),
        model: facts.model.clone(),
    };
    let lifted = assembly_mut(log)
        .pauses
        .iter_mut()
        .find(|pause| pause.key == key)
        .expect("the open pause was found");
    lifted.resumed = Some(resumed);
    Ok((key, log.root.revision))
}

/// Records the interruption `gap` of the Assembly whose Yard Log is `log`, ended as the agent
/// it names was heard on it again, at the branch's head `facts` gives; gives the pause's key.
/// None, and nothing changes, where Yard Log is closed, since it takes no more writes.
///
/// # Panics
///
/// Yard Log is plain: only an Assembly is interrupted.
pub fn carried_on(log: &mut YardLog, gap: &Gap, facts: &Facts) -> Option<PauseKey> {
    if log.is_closed() {
        return None;
    }
    let act = super::act(log, gap.at, Actor::Agent(gap.agent.clone()));
    let pause = interruption(gap.since, act, facts);
    let key = pause.key;
    assembly_mut(log).pauses.push(pause);
    Some(key)
}

/// The interruption since `since`, whose end `act` records, at the branch's head and with the
/// model `facts` gives.
pub(super) fn interruption(since: Time, act: Act, facts: &Facts) -> Pause {
    let deed = Deed {
        act,
        channel: None,
        recorder: None,
    };
    Pause {
        key: PauseKey::mint(),
        cause: Cause::Interruption,
        deed: deed.clone(),
        since: Some(since),
        reason: None,
        head: facts.head.clone(),
        resumed: Some(Resume {
            deed,
            model: facts.model.clone(),
        }),
    }
}

/// The key of the pause not yet lifted, where the person paused the Assembly.
fn open_pause(log: &YardLog) -> Option<PauseKey> {
    Some(log.assembly()?.open_pause()?.key)
}

fn assembly_mut(log: &mut YardLog) -> &mut crate::record::assembly::Assembly {
    log.root
        .assembly
        .as_deref_mut()
        .expect("only an Assembly is paused")
}
