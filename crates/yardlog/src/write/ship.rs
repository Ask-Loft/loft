//! Shipping and dropping an Assembly (the Features "Ship an Assembly" and "Drop an Assembly").
//! The agent records the pull request of the ship request as the forge gives it, each record kept
//! beside the earlier ones, once the person approved the ship request; a pull request recorded as
//! merged, with its merge commit, records the merge, ends the cycle as merged and closes Yard Log
//! as shipped. A drop closes Yard Log as any close does and records the person's reason and the
//! branch's head, ending the cycle as dropped; it is final, and the closing of its pull request is
//! the only record a dropped Assembly takes afterwards.

use super::Facts;
use crate::actor::act::{Actor, Agent, Time};
use crate::assembly::advance::end_current;
use crate::assembly::gates::passing;
use crate::log::YardLog;
use crate::record::assembly::{Dropped, Ending, Merged, PullRequest};
use crate::record::keys::{BlockKey, PullKey};
use crate::record::line::{GateId, SHIP_APPROVED};

/// The state a forge gives a merged pull request.
pub const MERGED: &str = "merged";

/// The state a forge gives a pull request closed without a merge.
pub const CLOSED: &str = "closed";

/// A record of the pull request of an Assembly's ship request, as the agent read it from the
/// forge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub url: String,
    pub number: u64,
    /// Its state, as the forge gave it.
    pub state: String,
    /// The commit pushed.
    pub commit: Option<String>,
    /// The merge commit and when the forge merged it, where it is merged.
    pub merge: Option<(String, Option<Time>)>,
    pub at: Time,
    pub agent: Agent,
}

/// Why a pull request was not recorded; nothing is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unshipped {
    #[error("only an Assembly records a pull request, and this Yard Log is plain")]
    Plain,
    #[error(
        "the Assembly is shipped: its Yard Log takes no record but the merge and the publish, \
         and the merge is recorded already"
    )]
    Shipped,
    #[error(
        "the Assembly is dropped: the closing of its pull request is the only record it takes, \
         with the state `closed`"
    )]
    Dropped,
    #[error("Yard Log is closed")]
    Closed,
    #[error(
        "the gate `ship-approved` has not passed: record the pull request once the person \
         approves the ship request"
    )]
    Unapproved,
    #[error("a pull request recorded as `merged` gives its merge commit")]
    NoMergeCommit,
}

/// Why a drop was refused; nothing is recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Undropped {
    #[error("only an Assembly is dropped, and this Yard Log is plain: close it without `--drop`")]
    Plain,
    #[error("Yard Log is closed")]
    Closed,
    #[error("a drop gives the person's reason: say why the Assembly is dropped")]
    NoReason,
}

/// Records `pull` for the Assembly whose Yard Log is `log`, and, where it is merged, the merge,
/// ending the cycle as merged and closing Yard Log. Gives the record's key and Yard Log's
/// revision.
///
/// # Errors
///
/// Yard Log is plain or closed; the Assembly is shipped; it is dropped and `pull` does not close
/// its pull request; the person has not approved the ship request; or a merged pull request gives
/// no merge commit.
pub fn pull(log: &mut YardLog, pull: &Pull, facts: &Facts) -> Result<(PullKey, u64), Unshipped> {
    let assembly = log.assembly().ok_or(Unshipped::Plain)?;
    let request = if assembly.dropped.is_some() {
        if pull.state != CLOSED {
            return Err(Unshipped::Dropped);
        }
        request_of(log, pull.number).ok_or(Unshipped::Unapproved)?
    } else if assembly.merged.is_some() {
        return Err(Unshipped::Shipped);
    } else if log.is_closed() {
        return Err(Unshipped::Closed);
    } else {
        let gate = GateId::parse(SHIP_APPROVED).expect("the gate of Ship");
        let (block, _) = passing(log, &gate).ok_or(Unshipped::Unapproved)?;
        block.key
    };
    let merge = match (pull.state.as_str(), &pull.merge) {
        (MERGED, None) => return Err(Unshipped::NoMergeCommit),
        (MERGED, Some(merge)) => Some(merge.clone()),
        _ => None,
    };
    let act = super::act(log, pull.at, Actor::Agent(pull.agent.clone()));
    let key = PullKey::mint();
    let record = PullRequest {
        key,
        act: act.clone(),
        request,
        url: pull.url.clone(),
        number: pull.number,
        state: pull.state.clone(),
        commit: pull.commit.clone(),
    };
    let assembly = log.root.assembly.as_deref_mut().expect("checked above");
    assembly.pulls.push(record);
    if let Some((commit, at)) = merge {
        assembly.merged = Some(Merged {
            act: act.clone(),
            commit,
            at,
        });
        end_current(assembly, Ending::Merged, &act, facts);
        super::respond::withdraw_open(log, &act);
        log.root.closed = Some(act);
    }
    Ok((key, log.root.revision))
}

/// The ship request a pull request numbered `number` serves: the one an earlier record of it
/// names, else the block serving the gate ship approved that the person last approved.
fn request_of(log: &YardLog, number: u64) -> Option<BlockKey> {
    let assembly = log.assembly()?;
    let recorded = (assembly.pulls.iter().rev())
        .find(|pull| pull.number == number)
        .map(|pull| pull.request);
    let gate = GateId::parse(SHIP_APPROVED).ok()?;
    recorded.or_else(|| passing(log, &gate).map(|(block, _)| block.key))
}

/// Drops the Assembly whose Yard Log is `log` for the person's `reason`, by `agent` at `at`: closes
/// Yard Log, withdrawing every open submission, records the drop with the branch's head and ends
/// the cycle as dropped. Gives Yard Log's revision.
///
/// # Errors
///
/// Yard Log is plain or closed already, or the drop gives no reason.
pub fn drop(
    log: &mut YardLog,
    reason: &str,
    (agent, at): (Agent, Time),
    facts: &Facts,
) -> Result<u64, Undropped> {
    if log.assembly().is_none() {
        return Err(Undropped::Plain);
    }
    if log.is_closed() {
        return Err(Undropped::Closed);
    }
    if reason.trim().is_empty() {
        return Err(Undropped::NoReason);
    }
    let revision = super::respond::close(log, agent, at).map_err(|_| Undropped::Closed)?;
    let act = log.root.closed.clone().expect("closed above");
    let assembly = log.root.assembly.as_deref_mut().expect("checked above");
    assembly.dropped = Some(Dropped {
        act: act.clone(),
        reason: reason.to_owned(),
        head: facts.head.clone(),
    });
    end_current(assembly, Ending::Dropped, &act, facts);
    Ok(revision)
}
