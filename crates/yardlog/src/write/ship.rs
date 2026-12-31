//! Shipping and dropping an Assembly (the Features "Ship an Assembly" and "Drop an Assembly").
//! The agent records the pull request of the ship request as the forge gives it, each record kept
//! beside the earlier ones, once the person approved the ship request; a pull request recorded as
//! merged, with its merge commit, records the merge, ends the cycle as merged and closes Yard Log
//! as shipped, keeping an agent's earlier close. [`pull`] says which of these records Yard Log
//! takes once an agent closed it or the person sent the Assembly back. Where the base branch holds
//! Yard Log and no merge is recorded, Yard Client records the merge as git gives it, in the same
//! way. A drop records the person's reason and the branch's head and ends the cycle as dropped,
//! closing Yard Log as any close does or keeping an agent's earlier close; it is final, and the
//! closing of its pull request is the only record a dropped Assembly takes afterwards. Where every
//! agent of the Assembly had gone unheard by its merge or its drop, the record of either records the
//! interruption it ended too, so that the time until then is paused and not at work.

use super::Facts;
use super::pause::interruption;
use crate::actor::act::{Act, Actor, Agent, Time};
use crate::assembly::advance::end_current;
use crate::assembly::figures::last_change;
use crate::assembly::gates::passing;
use crate::assembly::heard::interrupted_by;
use crate::assembly::standing::{State, standing};
use crate::log::{Block, Response, YardLog, order};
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
        "Yard Log is closed, and takes only the record of the merge or the closing of a pull \
         request recorded as `open`: record the pull request once it is merged, with its merge \
         commit"
    )]
    Closed,
    #[error(
        "Yard Log was closed while the gate `ship-approved` had not passed, so it takes no pull \
         request but one it holds already, not even the record of the merge"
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
    #[error("the Assembly has ended: it is {} already", .0.as_str())]
    Ended(State),
    #[error("a drop gives the person's reason: say why the Assembly is dropped")]
    NoReason,
}

/// Records `pull` for the Assembly whose Yard Log is `log`, and, where it is merged, the merge,
/// ending the cycle as merged and closing Yard Log unless an agent closed it already. Once the
/// Assembly is shipped, its merge recorded or shown by the base branch, it takes two more: a merged
/// pull request, which takes the place of a merge recorded from the base branch, and the closing of
/// one recorded as open, as after a merge made by hand, which leaves a merge recorded as it is and
/// else records the one shown. The end of one recorded as open is taken once the person sent the
/// Assembly back too, and so is, in closed Yard Log, the merge of one recorded as closed, as where
/// the forge opened it again. A record names the ship request the person approved, else the one the
/// pull request was recorded for before; in a dropped Assembly the latter comes first. Gives the
/// record's key and Yard Log's revision.
///
/// # Errors
///
/// Yard Log is plain; closed while the gate `ship-approved` had not passed, whether or not the merge
/// the base branch showed is recorded, with no pull request recorded as merged and none of `pull`'s
/// number; closed and `pull` is neither merged nor the closing of one recorded as open; the Assembly
/// is shipped; it is dropped and `pull` does not close its pull request; Yard Log is open, the
/// person has not approved the ship request and `pull` ends no pull request recorded as open; or
/// `pull` leaves out what its state needs.
pub fn pull(log: &mut YardLog, pull: &Pull, facts: &Facts) -> Result<(PullKey, u64), Unshipped> {
    let assembly = log.assembly().ok_or(Unshipped::Plain)?;
    let shipped = assembly.merged.is_some() || pull.shown.is_some();
    let by_forge = source(assembly) == MergeSource::Forge;
    // The ship request the person approved, and the one of an earlier record of the pull request:
    // of any, and of one recorded as open that `pull` ends.
    let approved = approved_request(log);
    let held = latest(log, pull.number).map(|held| held.request);
    let ended = open_request(log, pull.number).filter(|_| pull.state != PullState::Open);
    let follows = match pull.state {
        PullState::Merged => !by_forge,
        PullState::Open | PullState::Closed => ended.is_some(),
    };
    let request = if assembly.dropped.is_some() {
        if pull.state != PullState::Closed {
            return Err(Unshipped::Dropped);
        }
        held.or(approved).ok_or(Unshipped::Unapproved)?
    } else if log.is_closed() && !by_forge && approved.or(held).is_none() {
        // Closed Yard Log takes no answer, so the gate stands as it did at the close, whether the
        // agent or the merge the base branch showed closed it. The record of a merged pull request
        // shipped it all the same, so what follows that one is refused as to a shipped Assembly.
        return Err(Unshipped::ClosedUnapproved);
    } else if shipped && !follows {
        return Err(Unshipped::Shipped);
    } else if log.is_closed() && pull.state != PullState::Merged && ended.is_none() {
        return Err(Unshipped::Closed);
    } else {
        // Closed Yard Log takes no new ship request, so the merge of any pull request it holds
        // serves the one that pull request was recorded for.
        let ended = if log.is_closed() { held } else { ended };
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

/// Records `merge` in the Assembly whose Yard Log is `log`, by `act`, and ends the Assembly as
/// merged, the interruption under way since `since` with it.
fn merged(log: &mut YardLog, act: Act, (commit, at): Merge, since: Option<Time>, facts: &Facts) {
    let assembly = log.root.assembly.as_deref_mut().expect("an Assembly");
    assembly.merged = Some(Merged {
        act: act.clone(),
        commit,
        at,
    });
    end(log, Ending::Merged, act, since, facts);
}

/// Ends the Assembly whose Yard Log is `log` by `act`: its cycle, as `how` says, and the
/// interruption under way since `since`, where one was; and, where Yard Log is open, closes it,
/// withdrawing every open submission. An agent's earlier close is kept.
fn end(log: &mut YardLog, how: Ending, act: Act, since: Option<Time>, facts: &Facts) {
    let assembly = log.root.assembly.as_deref_mut().expect("an Assembly");
    let ended = since.map(|since| interruption(since, act.clone(), facts));
    assembly.pauses.extend(ended);
    end_current(assembly, how, &act, facts);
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

/// Whether the Assembly whose Yard Log its agent closed still waits for its merge, which that
/// closed Yard Log takes as a pull request recorded as merged: the Assembly is neither shipped nor
/// dropped, and one of its pull requests is recorded as open, as where the person sent it back
/// since, or the person approved its ship request and no pull request is recorded since. One
/// recorded before that approval served an earlier one, though the ship request may be the same
/// block, sent again. Where the forge closed the last one without a merge, none is expected, though
/// Yard Log takes the record of one all the same, as where the forge opened it again.
#[must_use]
pub fn waits_for_merge(log: &YardLog) -> bool {
    log.assembly().is_some_and(|assembly| {
        let pulls = || assembly.pulls.iter();
        let is_unserved = |(_, approval): (_, &Response)| {
            let approved = order(&approval.act, approval.key.key());
            pulls().all(|pull| order(&pull.act, pull.key.key()) < approved)
        };
        log.is_closed()
            && assembly.is_under_way()
            && (pulls().any(|pull| open_request(log, pull.number).is_some())
                || approval(log).is_some_and(is_unserved))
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
        assembly.is_under_way() && !forge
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

/// The ship request the person approved: the block that passes the gate ship approved. None where
/// it does not pass, as before the approval or once the person sent the Assembly back.
fn approved_request(log: &YardLog) -> Option<BlockKey> {
    approval(log).map(|(block, _)| block.key)
}

/// The approval that passes the gate ship approved, with the ship request it approved.
fn approval(log: &YardLog) -> Option<(&Block, &Response)> {
    let gate = GateId::parse(SHIP_APPROVED).expect("the gate of Ship");
    passing(log, &gate)
}

/// Drops the Assembly whose Yard Log is `log` for the person's `reason`, by `agent` at `at`: records
/// the drop with the branch's head, ends the cycle as dropped and the interruption the drop ended,
/// where one was, and closes Yard Log, withdrawing every open submission, unless an agent closed it
/// already. Gives Yard Log's revision.
///
/// # Errors
///
/// Yard Log is plain, the Assembly is shipped or dropped already, or the drop gives no reason.
pub fn drop(
    log: &mut YardLog,
    reason: &str,
    (agent, at): (Agent, Time),
    facts: &Facts,
) -> Result<u64, Undropped> {
    let standing = standing(log, false).ok_or(Undropped::Plain)?;
    if !standing.assembly.is_under_way() {
        return Err(Undropped::Ended(standing.state));
    }
    if reason.trim().is_empty() {
        return Err(Undropped::NoReason);
    }
    let since = interrupted_by(log, at, &facts.heard);
    let act = super::act(log, at, Actor::Agent(agent));
    let assembly = log.root.assembly.as_deref_mut().expect("checked above");
    assembly.dropped = Some(Dropped {
        act: act.clone(),
        reason: reason.to_owned(),
        head: facts.head.clone(),
    });
    end(log, Ending::Dropped, act, since, facts);
    Ok(log.root.revision)
}
