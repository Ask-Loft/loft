//! Shipping and dropping an Assembly (the Features "Ship an Assembly" and "Drop an Assembly").
//! The agent records the pull request of the ship request as the forge gives it, each record kept
//! beside the earlier ones, once the person approved the ship request; a pull request recorded as
//! merged, with its merge commit, records the merge, ends the cycle as merged and closes Yard Log
//! as shipped, keeping an agent's earlier close; Yard Log an agent closed takes no other pull
//! request until its merge is recorded, and Yard Log closed while the ship request was not approved
//! takes the merge of a pull request recorded as open alone. A pull request recorded as open ends as
//! the forge says, even once the person sent the Assembly back. Where the base branch holds Yard Log
//! and no merge is recorded, Yard Client records the merge as git gives it, in the same way. Where
//! every agent of the Assembly had gone unheard by its merge, the record of the merge records the
//! interruption it ended too, so that the time until the merge is paused and not at work. A drop
//! closes Yard Log as any close does and records the person's reason and the branch's head, ending
//! the cycle as dropped; it is final, and the closing of its pull request is the only record a
//! dropped Assembly takes afterwards.

use super::Facts;
use super::pause::interruption;
use crate::actor::act::{Act, Actor, Agent, Time};
use crate::assembly::advance::end_current;
use crate::assembly::figures::last_change;
use crate::assembly::gates::passing;
use crate::assembly::heard::interrupted_by;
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

    /// Whether `pull` is recorded in this state.
    #[must_use]
    pub fn is_of(self, pull: &PullRequest) -> bool {
        Self::given(&pull.state) == Some(self)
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
    /// The merge the base branch shows and Yard Log does not record, where it is not merged: the
    /// person merged the branch by hand, so the forge gives no merge to record.
    pub shown: Option<Shown>,
    pub at: Time,
    pub agent: Agent,
}

/// Why a pull request was not recorded; nothing is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unshipped {
    #[error("only an Assembly records a pull request, and this Yard Log is plain")]
    Plain,
    #[error(
        "the Assembly is shipped: it takes no record but its merge, the closing of its open pull \
         request and its publish"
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
/// ending the cycle as merged and closing Yard Log unless an agent closed it already. Once the
/// Assembly is shipped, its merge recorded or shown by the base branch, it takes two more: a merged
/// pull request, which takes the place of a merge recorded from the base branch, and the closing of
/// one recorded as open, as after a merge made by hand, which leaves a merge recorded as it is and
/// else records the one shown. The end of one recorded as open is taken once the person sent the
/// Assembly back too, with the ship request it was recorded for. Gives the record's key and Yard
/// Log's revision.
///
/// # Errors
///
/// Yard Log is plain; closed while the gate `ship-approved` had not passed, whether or not the merge
/// the base branch showed is recorded, with no pull request recorded as merged, and `pull` is of
/// none recorded as open; closed and `pull` is not merged, as [`takes_the_merge`] says; the Assembly
/// is shipped; it is dropped and `pull` does not close its pull request; the person has not approved
/// the ship request and `pull` ends no pull request recorded as open; or `pull` leaves out what its
/// state needs.
pub fn pull(log: &mut YardLog, pull: &Pull, facts: &Facts) -> Result<(PullKey, u64), Unshipped> {
    let assembly = log.assembly().ok_or(Unshipped::Plain)?;
    let (approved, open) = (approved_request(log), open_request(log, pull.number));
    let shipped = assembly.merged.is_some() || pull.shown.is_some();
    let by_forge = source(assembly) == MergeSource::Forge;
    let follows = shipped
        && match pull.state {
            PullState::Merged => !by_forge,
            PullState::Closed => open.is_some(),
            PullState::Open => false,
        };
    let request = if assembly.dropped.is_some() {
        if pull.state != PullState::Closed {
            return Err(Unshipped::Dropped);
        }
        request_of(log, pull.number).ok_or(Unshipped::Unapproved)?
    } else if log.is_closed() && !by_forge && approved.or(open).is_none() {
        // Closed Yard Log takes no answer, so the gate stands as it did at the close, whether the
        // agent or the merge the base branch showed closed it. The record of a merged pull request
        // shipped it all the same, so what follows that one is refused as to a shipped Assembly.
        return Err(Unshipped::ClosedUnapproved);
    } else if shipped && !follows {
        return Err(Unshipped::Shipped);
    } else if log.is_closed() && !follows && pull.state != PullState::Merged {
        return Err(Unshipped::Closed);
    } else {
        let ended = open.filter(|_| pull.state != PullState::Open);
        approved.or(ended).ok_or(Unshipped::Unapproved)?
    };
    let merge = whole(pull)?;
    let since = (merge.as_ref())
        .and_then(|(_, at)| interrupted_by(log, at.unwrap_or(pull.at), &facts.heard));
    // Dated before the pull request is recorded, which is a change to Yard Log of its own.
    let shown = (pull.shown.clone()).map(|shown| merge_from_base(log, shown));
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
            // The base branch held the merge by the time recorded, so a later one the forge gives,
            // as after a push hours later, is not when the work was merged.
            seen.commit = commit;
            seen.at = seen.at.into_iter().chain(at).min();
        } else {
            merged(log, act, (commit, at), since, facts);
        }
    } else if let Some(shown) = shown {
        let recorder = Actor::Agent(pull.agent.clone());
        seen(log, shown, (recorder, pull.at), facts);
    }
    Ok((key, log.root.revision))
}

/// Records `merge` in the Assembly whose Yard Log is `log`, by `act`: ends its cycle as merged and
/// the interruption under way since `since`, where one was; and, where Yard Log is open, closes
/// it, withdrawing every open submission.
fn merged(log: &mut YardLog, act: Act, (commit, at): Merge, since: Option<Time>, facts: &Facts) {
    let assembly = log.root.assembly.as_deref_mut().expect("an Assembly");
    let ended = since.map(|since| interruption(since, act.clone(), facts));
    assembly.pauses.extend(ended);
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

/// What the base branch shows of an Assembly's merge, as [`merge_from_base`] reads it: the commit
/// of its first-parent chain that merged the Assembly's branch, at its committer time, and, where it
/// took over the branch's own commits unchanged, the newest commit both hold.
pub type Shown = (Seen, Option<String>);

/// Whether Yard Log `log`, which its agent closed while the Assembly waited for its merge, takes
/// the record of the merge as a pull request recorded as merged: Yard Log is closed, the Assembly
/// is neither shipped nor dropped, and the person approved its ship request, or a pull request is
/// recorded as open, as where the person sent the Assembly back since. Closed Yard Log takes no other
/// pull request.
#[must_use]
pub fn takes_the_merge(log: &YardLog) -> bool {
    log.assembly().is_some_and(|assembly| {
        let waits = log.is_closed() && assembly.dropped.is_none() && assembly.merged.is_none();
        let mut open = (assembly.pulls.iter()).filter_map(|pull| open_request(log, pull.number));
        waits && approved_request(log).or_else(|| open.next()).is_some()
    })
}

/// Whether the Assembly whose Yard Log is `log` awaits the record of the merge its base branch
/// shows: it is not dropped and its merge is not recorded, and its agent is not left to record the
/// merge from the forge instead, as it is where its last pull request is recorded as open and Yard
/// Log is open. The agent that closed Yard Log might never come back to record the merge.
#[must_use]
pub fn awaits_merge(log: &YardLog) -> bool {
    log.assembly().is_some_and(|assembly| {
        let open = (assembly.pulls.last()).is_some_and(|pull| PullState::Open.is_of(pull));
        let forge = open && !log.is_closed();
        assembly.dropped.is_none() && assembly.merged.is_none() && !forge
    })
}

/// Whether it counts for Yard Log `log` that its base branch holds it, which only git knows: its
/// merge closed it all the same where it is open, and shipped its Assembly all the same where the
/// agent closed it first and no one recorded the merge.
#[must_use]
pub fn may_be_merged(log: &YardLog) -> bool {
    !log.is_closed() || awaits_merge(log)
}

/// The merge of the Assembly whose Yard Log is `log` that git gives once the base branch holds
/// Yard Log. Where the base branch took over the branch's own commits unchanged, as a
/// fast-forward does, the merge is `took_over`, the newest commit that both the base branch and
/// the Assembly's head hold, dated by the last change Yard Log holds, since git keeps no time of
/// such a merge. Otherwise it is `arrival`, the commit of the base branch's first-parent chain that
/// merged the Assembly's branch, which a merge or a squash makes, at its committer time.
#[must_use]
pub fn merge_from_base(log: &YardLog, (arrival, took_over): Shown) -> Seen {
    match took_over {
        Some(commit) => (commit, last_change(log)),
        None => arrival,
    }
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
    let since = interrupted_by(log, merged_at, &facts.heard);
    let act = super::act(log, at, actor);
    merged(log, act, (commit, Some(merged_at)), since, facts);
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
    if (assembly.pulls.iter()).any(|pull| PullState::Merged.is_of(pull)) {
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
    let close = log.root.closed.as_ref().map(|close| close.revision);
    let closed = |act: &Act| Some(act.revision) == close;
    log.assembly().is_some_and(|assembly| {
        (assembly.merged.iter()).any(|merged| closed(&merged.act))
            && !(assembly.pulls.iter()).any(|pull| closed(&pull.act))
    })
}

/// The latest record of the pull request numbered `number` in `log`, where it holds one.
fn latest(log: &YardLog, number: u64) -> Option<&PullRequest> {
    let mut pulls = log.assembly()?.pulls.iter().rev();
    pulls.find(|pull| pull.number == number)
}

/// The ship request of the pull request numbered `number` where it is recorded in `log` as open. It
/// serves the pull request's end too: the forge may merge or close it once the person sent the
/// Assembly back.
fn open_request(log: &YardLog, number: u64) -> Option<BlockKey> {
    let open = latest(log, number).filter(|pull| PullState::Open.is_of(pull));
    open.map(|pull| pull.request)
}

/// The ship request a pull request numbered `number` serves: the one an earlier record of it
/// names, else the one the person approved.
fn request_of(log: &YardLog, number: u64) -> Option<BlockKey> {
    let recorded = latest(log, number).map(|pull| pull.request);
    recorded.or_else(|| approved_request(log))
}

/// The ship request the person approved: the block that passes the gate ship approved. None where
/// it does not pass, as before the approval or once the person sent the Assembly back.
fn approved_request(log: &YardLog) -> Option<BlockKey> {
    let gate = GateId::parse(SHIP_APPROVED).expect("the gate of Ship");
    passing(log, &gate).map(|(block, _)| block.key)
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
