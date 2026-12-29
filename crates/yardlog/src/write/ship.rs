//! Shipping and dropping an Assembly (the Features "Ship an Assembly" and "Drop an Assembly").
//! The agent records the pull request of the ship request as the forge gives it, each record kept
//! beside the earlier ones, once the person approved the ship request; a pull request recorded as
//! merged, with its merge commit, records the merge, ends the cycle as merged and closes Yard Log
//! as shipped, keeping an agent's earlier close; Yard Log an agent closed takes no other pull
//! request. Where the base branch holds Yard Log and no merge is recorded, Yard Client records the
//! merge as git gives it, in the same way. A drop closes Yard Log as any close does and records the
//! person's reason and the branch's head, ending the cycle as dropped; it is final, and the
//! closing of its pull request is the only record a dropped Assembly takes afterwards.

use super::Facts;
use crate::actor::act::{Act, Actor, Agent, Time};
use crate::assembly::advance::end_current;
use crate::assembly::figures::last_change;
use crate::assembly::gates::passing;
use crate::log::YardLog;
use crate::record::assembly::{Assembly, Dropped, Ending, Merged, PullRequest};
use crate::record::body::words;
use crate::record::keys::{BlockKey, PullKey};
use crate::record::line::{GateId, SHIP_APPROVED};

words! {
    /// The state of a pull request: `closed` is one closed without a merge.
    PullState { Open = "open", Closed = "closed", Merged = "merged" }
}

impl PullState {
    /// Reads a state in any case, as a forge's own command line may print it in capitals.
    #[must_use]
    pub fn given(text: &str) -> Option<Self> {
        Self::parse(&text.to_lowercase())
    }
}

/// A merge commit and, where the forge gave it, when it was merged.
pub type Merge = (String, Option<Time>);

/// A record of the pull request of an Assembly's ship request, as the agent read it from the
/// forge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub url: String,
    pub number: u64,
    pub state: PullState,
    /// The commit pushed, which an open pull request gives.
    pub commit: Option<String>,
    /// The merge, where it is merged.
    pub merge: Option<Merge>,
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
    #[error(
        "Yard Log is closed, and takes the record of the merge alone: record the pull request \
         once it is merged, with its merge commit"
    )]
    Closed,
    #[error(
        "Yard Log was closed while the gate `ship-approved` had not passed, so it takes no pull \
         request, not even the record of the merge"
    )]
    ClosedUnapproved,
    #[error(
        "the gate `ship-approved` has not passed: record the pull request once the person \
         approves the ship request"
    )]
    Unapproved,
    #[error("a pull request recorded as `merged` gives its merge commit")]
    NoMergeCommit,
    #[error("a pull request recorded as `open` gives the commit pushed to it")]
    NoCommit,
    #[error("a pull request gives its address, and this one is blank")]
    NoAddress,
    #[error("a pull request gives its number, which is 1 or more")]
    NoNumber,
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
/// ending the cycle as merged and closing Yard Log unless an agent closed it already; a merged pull
/// request takes the place of a merge recorded from the base branch, which ended the cycle
/// already. Gives the record's key and Yard Log's revision.
///
/// # Errors
///
/// Yard Log is plain; closed while the gate `ship-approved` had not passed, or closed and `pull`
/// is not merged, as [`takes_the_merge`] says; the Assembly is shipped; it is dropped and `pull`
/// does not close its pull request; the person has not approved the ship request; or `pull` leaves
/// out what its state needs.
pub fn pull(log: &mut YardLog, pull: &Pull, facts: &Facts) -> Result<(PullKey, u64), Unshipped> {
    let assembly = log.assembly().ok_or(Unshipped::Plain)?;
    let is_merged = pull.state == PullState::Merged;
    let replaces = is_merged && assembly.merged.is_some() && source(assembly) == MergeSource::Base;
    let request = if assembly.dropped.is_some() {
        if pull.state != PullState::Closed {
            return Err(Unshipped::Dropped);
        }
        request_of(log, pull.number).ok_or(Unshipped::Unapproved)?
    } else if assembly.merged.is_some() && !replaces {
        return Err(Unshipped::Shipped);
    } else if log.is_closed() && !replaces {
        let request = merge_request(log).ok_or(Unshipped::ClosedUnapproved)?;
        if !is_merged {
            return Err(Unshipped::Closed);
        }
        request
    } else {
        let passed = passing(log, &ship_gate()).map(|(block, _)| block.key);
        passed.ok_or(Unshipped::Unapproved)?
    };
    let merge = whole(pull)?;
    let act = super::act(log, pull.at, Actor::Agent(pull.agent.clone()));
    let key = PullKey::mint();
    let record = PullRequest {
        key,
        act: act.clone(),
        request,
        url: pull.url.clone(),
        number: pull.number,
        state: pull.state.as_str().to_owned(),
        commit: pull.commit.clone(),
    };
    let assembly = log.root.assembly.as_deref_mut().expect("checked above");
    assembly.pulls.push(record);
    if let Some((commit, at)) = merge {
        if let Some(seen) = assembly.merged.as_mut() {
            // A time the forge does not give keeps the one git gave.
            seen.commit = commit;
            seen.at = at.or(seen.at);
        } else {
            merged(log, act, (commit, at), facts);
        }
    }
    Ok((key, log.root.revision))
}

/// Records `merge` in the Assembly whose Yard Log is `log`, by `act`: ends its cycle as merged
/// and, where Yard Log is open, closes it, withdrawing every open submission.
fn merged(log: &mut YardLog, act: Act, (commit, at): Merge, facts: &Facts) {
    let assembly = log.root.assembly.as_deref_mut().expect("an Assembly");
    assembly.merged = Some(Merged {
        act: act.clone(),
        commit,
        at,
    });
    end_current(assembly, Ending::Merged, &act, facts);
    if !log.is_closed() {
        super::respond::withdraw_open(log, &act);
        log.root.closed = Some(act);
    }
}

/// Checks that `pull` holds what its state needs, and gives its merge where it is merged: every
/// pull request its address and its number, an open one the commit pushed and a merged one the
/// merge commit. A commit of blanks alone counts as none.
fn whole(pull: &Pull) -> Result<Option<Merge>, Unshipped> {
    if pull.url.trim().is_empty() {
        return Err(Unshipped::NoAddress);
    }
    if pull.number == 0 {
        return Err(Unshipped::NoNumber);
    }
    let is_given = |commit: &str| !commit.trim().is_empty();
    match pull.state {
        PullState::Open if !pull.commit.as_deref().is_some_and(is_given) => {
            Err(Unshipped::NoCommit)
        }
        PullState::Merged => (pull.merge.clone())
            .filter(|(commit, _)| is_given(commit))
            .map(Some)
            .ok_or(Unshipped::NoMergeCommit),
        PullState::Open | PullState::Closed => Ok(None),
    }
}

/// A merge as git gives it on the base branch: its commit and when it was merged.
pub type Seen = (String, Time);

/// Whether Yard Log `log`, which its agent closed while the Assembly waited for its merge, takes
/// the record of the merge as a pull request recorded as merged: Yard Log is closed, the Assembly
/// is neither shipped nor dropped, and the person approved its ship request. Closed Yard Log takes
/// no other pull request.
#[must_use]
pub fn takes_the_merge(log: &YardLog) -> bool {
    merge_request(log).is_some()
}

/// The ship request whose merge closed Yard Log `log` takes, as [`takes_the_merge`] says.
fn merge_request(log: &YardLog) -> Option<BlockKey> {
    let assembly = log.assembly()?;
    let waits = log.is_closed() && assembly.dropped.is_none() && assembly.merged.is_none();
    let passed = || passing(log, &ship_gate()).map(|(block, _)| block.key);
    waits.then(passed).flatten()
}

/// The gate ship approved, which the person passes by approving the ship request.
fn ship_gate() -> GateId {
    GateId::parse(SHIP_APPROVED).expect("the gate of Ship")
}

/// Whether the Assembly whose Yard Log is `log` awaits the record of the merge its base branch
/// shows: it is not dropped and its merge is not recorded, and its agent is not left to record the
/// merge from the forge instead, as it is where its last pull request is recorded as open and Yard
/// Log is open. The agent that closed Yard Log might never come back to record the merge.
#[must_use]
pub fn awaits_merge(log: &YardLog) -> bool {
    log.assembly().is_some_and(|assembly| {
        let open = (assembly.pulls.last())
            .is_some_and(|pull| PullState::given(&pull.state) == Some(PullState::Open));
        let forge = open && !log.is_closed();
        assembly.dropped.is_none() && assembly.merged.is_none() && !forge
    })
}

/// The merge of the Assembly whose Yard Log is `log` that git gives once the base branch holds
/// Yard Log: `arrival`, the oldest commit of the base branch's first-parent chain that added Yard
/// Log, at its committer time, where that commit was made once the cycle under way started, as a
/// merge or a squash makes one. A commit made before is the branch's own, which the base branch
/// took over unchanged: the merge is then `head`, the commit checked out, or the arrival where
/// none is, dated by the last change Yard Log holds.
#[must_use]
pub fn merge_from_base(log: &YardLog, (commit, at): Seen, head: Option<String>) -> Seen {
    let started = (log.assembly().and_then(Assembly::current)).map(|cycle| cycle.act.at);
    if started.is_none_or(|started| at >= started) {
        return (commit, at);
    }
    (head.unwrap_or(commit), last_change(log))
}

/// Records `merge`, the merge the base branch shows, by `actor` at `at`, for the Assembly whose
/// Yard Log is `log`, as a pull request recorded as merged does; an agent's earlier close is kept.
/// Gives Yard Log's revision; none, and nothing changes, where the Assembly awaits no such merge.
pub fn seen(
    log: &mut YardLog,
    (commit, merged_at): Seen,
    (actor, at): (Actor, Time),
    facts: &Facts,
) -> Option<u64> {
    if !awaits_merge(log) {
        return None;
    }
    let act = super::act(log, at, actor);
    merged(log, act, (commit, Some(merged_at)), facts);
    Some(log.root.revision)
}

words! {
    /// Where Yard Client learned of an Assembly's merge: from the forge, as the agent recorded its
    /// pull request merged, or from the base branch that holds its Yard Log.
    MergeSource { Forge = "forge", Base = "base" }
}

/// Where Yard Client learned of `assembly`'s merge: the forge where a pull request is recorded as
/// merged, else the base branch.
#[must_use]
pub fn source(assembly: &Assembly) -> MergeSource {
    let forged = (assembly.pulls.iter())
        .any(|pull| PullState::given(&pull.state) == Some(PullState::Merged));
    if forged {
        MergeSource::Forge
    } else {
        MergeSource::Base
    }
}

/// Whether the record of the merge the base branch showed closed Yard Log `log`: the close is the
/// merge's own Act, which no pull request recorded, even where a pull request recorded as merged
/// took the merge's place afterwards.
#[must_use]
pub fn closed_by_seen_merge(log: &YardLog) -> bool {
    let Some(assembly) = log.assembly() else {
        return false;
    };
    match (&assembly.merged, &log.root.closed) {
        (Some(merged), Some(closed)) => {
            let by_pull = (assembly.pulls.iter()).any(|pull| pull.act.revision == closed.revision);
            merged.act.revision == closed.revision && !by_pull
        }
        _ => false,
    }
}

/// The ship request a pull request numbered `number` serves: the one an earlier record of it
/// names, else the block serving the gate ship approved that the person last approved.
fn request_of(log: &YardLog, number: u64) -> Option<BlockKey> {
    let assembly = log.assembly()?;
    let recorded = (assembly.pulls.iter().rev())
        .find(|pull| pull.number == number)
        .map(|pull| pull.request);
    recorded.or_else(|| passing(log, &ship_gate()).map(|(block, _)| block.key))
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
