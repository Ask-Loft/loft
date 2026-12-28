//! Shipping and dropping an Assembly (the Features "Ship an Assembly" and "Drop an Assembly").
//! The agent records the pull request of the ship request as the forge gives it, each record kept
//! beside the earlier ones, once the person approved the ship request, and as open only while no
//! move of the base waits on the person (the Feature "Follow the base"); a pull request recorded as
//! merged, with its merge commit, records the merge with the station it found the Assembly at, ends
//! the cycle as merged, closes each stage and task still open and closes Yard Log as shipped; it is
//! taken at any station once the person approved a ship request in any cycle, as a return may leave
//! Ship before the merge. A drop closes Yard Log as any close does and records the person's reason and the
//! branch's head, ending the cycle as dropped; it is final, and the closing of its pull request is
//! the only record a dropped Assembly takes afterwards.

use super::Facts;
use crate::actor::act::{Act, Actor, Agent, Time};
use crate::assembly::advance::end_current;
use crate::assembly::base_move;
use crate::assembly::gates::{ever_approved, passing};
use crate::log::{Block, Version, YardLog};
use crate::record::assembly::{Assembly, Dropped, Ending, Merged, PullRequest};
use crate::record::body::{Body, Status, TaskState, words};
use crate::record::keys::{BlockKey, CycleKey, PullKey, VersionKey};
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
    #[error("Yard Log is closed")]
    Closed,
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
    #[error(
        "a pull request's address is an absolute `http` or `https` address, as the forge gives \
         it, with no blank in it, and this one is not"
    )]
    NotWeb,
    #[error("a pull request gives its number, which is 1 or more")]
    NoNumber,
    /// A move of the base waits on the person (the Feature "Follow the base"), as the message
    /// says.
    #[error("the pull request is not recorded as open: {0}")]
    BaseMoved(String),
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
/// its pull request; the gate ship approved has not passed, or for a merge the person never
/// approved a ship request; or `pull` leaves out what its state needs.
pub fn pull(log: &mut YardLog, pull: &Pull, facts: &Facts) -> Result<(PullKey, u64), Unshipped> {
    let assembly = log.assembly().ok_or(Unshipped::Plain)?;
    let request = if assembly.dropped.is_some() {
        if pull.state != PullState::Closed {
            return Err(Unshipped::Dropped);
        }
        request_of(log, pull.number).ok_or(Unshipped::Unapproved)?
    } else if assembly.merge_recorded() {
        return Err(Unshipped::Shipped);
    } else if log.is_closed() {
        return Err(Unshipped::Closed);
    } else {
        // A merge is a fact the forge reports: it is taken at any station once the person
        // approved a ship request in any cycle, though a return has since unpassed the gate.
        let gate = GateId::parse(SHIP_APPROVED).expect("the gate of Ship");
        let approved = if pull.state == PullState::Merged {
            ever_approved(log, &gate)
        } else {
            passing(log, &gate)
        };
        approved.ok_or(Unshipped::Unapproved)?.0.key
    };
    let station =
        (log.assembly().and_then(|assembly| assembly.current())).map(|cycle| cycle.station.clone());
    let merge = pull.checked()?;
    if pull.state == PullState::Open
        && let Some(waits) = base_move::move_waits(log, &facts.base)
    {
        return Err(Unshipped::BaseMoved(waits));
    }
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
        assembly.merged = Some(Merged {
            act: act.clone(),
            commit,
            at,
            station,
        });
        end_current(assembly, Ending::Merged, &act, facts);
        close_open(log, &act);
        super::respond::withdraw_open(log, &act);
        log.root.closed = Some(act);
    }
    Ok((key, log.root.revision))
}

/// The reason a task still open as the Assembly ships is dropped with.
pub const SHIPPED: &str = "The Assembly shipped.";

/// Closes with `act` each stage and each task of `log` still open, as the write that ships an
/// Assembly does, and as a read of an Assembly the base branch holds reads it: a stage `active`
/// is made `done` and one `planned` `dropped`; a task `active` is made `done` and one `open`
/// `dropped`, with [`SHIPPED`] as its reason, recording the cycle the Assembly was last in.
pub fn close_open(log: &mut YardLog, act: &Act) {
    let cycle = (log.assembly().and_then(Assembly::current)).map(|cycle| cycle.key);
    for file in &mut log.stages {
        close(&mut file.stage, act, None);
        for block in &mut file.blocks {
            close(block, act, cycle);
        }
    }
}

/// Closes the stage or the task `block` with `act` where it is still open; a task's new version
/// records `cycle`.
fn close(block: &mut Block, act: &Act, cycle: Option<CycleKey>) {
    let mut body = block.current().body.clone();
    let closed = match &mut body {
        Body::Stage(stage) => {
            let status = match stage.status {
                Status::Active => Status::Done,
                Status::Planned => Status::Dropped,
                Status::Done | Status::Dropped => return,
            };
            stage.status = status;
            None
        }
        Body::Task(task) => {
            match task.state {
                TaskState::Active => task.state = TaskState::Done,
                TaskState::Open => {
                    task.state = TaskState::Dropped;
                    task.reason = Some(SHIPPED.to_owned());
                }
                TaskState::Done | TaskState::Dropped => return,
            }
            cycle
        }
        _ => return,
    };
    block.versions.push(Version {
        key: VersionKey::mint(),
        act: act.clone(),
        arrived: None,
        body,
        cycle: closed,
        repeats: None,
    });
}

impl Pull {
    /// Checks that the record holds what its state needs, and gives its merge where it is merged:
    /// every pull request its address, a web address, and its number, an open one the commit
    /// pushed and a merged one the merge commit. A commit of blanks alone counts as none.
    ///
    /// # Errors
    ///
    /// The record leaves out what its state needs, or its address is no web address.
    pub fn checked(&self) -> Result<Option<Merge>, Unshipped> {
        if self.url.trim().is_empty() {
            return Err(Unshipped::NoAddress);
        }
        if !is_web_address(&self.url) {
            return Err(Unshipped::NotWeb);
        }
        if self.number == 0 {
            return Err(Unshipped::NoNumber);
        }
        let is_given = |commit: &str| !commit.trim().is_empty();
        match self.state {
            PullState::Open if !self.commit.as_deref().is_some_and(is_given) => {
                Err(Unshipped::NoCommit)
            }
            PullState::Merged => (self.merge.clone())
                .filter(|(commit, _)| is_given(commit))
                .map(Some)
                .ok_or(Unshipped::NoMergeCommit),
            PullState::Open | PullState::Closed => Ok(None),
        }
    }
}

/// Whether `url` is an absolute `http` or `https` address, as a forge gives a pull request's: the
/// scheme, in any case, then `//` and a host, with no blank or control character anywhere. Every
/// other address is none, whatever its scheme, so that no page that links a pull request by its
/// address can be made to run a script or open a file.
fn is_web_address(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ["http", "https"]
        .iter()
        .any(|web| scheme.eq_ignore_ascii_case(web))
        && !host.is_empty()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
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
