//! The person's answers, outcomes and comments, and the changes of a submission's state and of
//! Yard Log's that agents make: withdrawing a submission, taking one up, and closing Yard Log.

mod comment;

pub use comment::{Commented, comment};

use super::Facts;
use super::back::Unreturned;
use super::rules::words;
use crate::actor::act::{Act, Actor, Agent, Channel, Time};
use crate::assembly::returns;
use crate::log::{Change, Given, Happened, Response, YardLog};
use crate::query::{self, State};
use crate::record::body::{Body, Verdict};
use crate::record::keys::{BlockKey, ResponseKey, SubmissionKey};
use crate::record::line::StationId;

/// One answer or outcome the person gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub block: BlockKey,
    pub given: Given,
}

/// Who answers, when, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answering {
    pub at: Time,
    pub name: String,
    pub email: String,
    pub channel: Channel,
}

/// What answering recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub revision: u64,
    /// The blocks whose answer or outcome was recorded.
    pub recorded: Vec<BlockKey>,
    /// The blocks answered or decided elsewhere first, with the channel of the answer that
    /// counts; their replies were refused.
    pub elsewhere: Vec<(BlockKey, Channel)>,
    /// The submissions these answers completed.
    pub completed: Vec<SubmissionKey>,
}

/// Why a change was refused; a refused change writes nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("Yard Log is closed")]
    Closed,
    #[error("Yard Log holds no block {0}")]
    NoBlock(BlockKey),
    #[error("block `{block}`: {message}")]
    Invalid { block: String, message: String },
    #[error("Yard Log holds no submission {0}")]
    NoSubmission(SubmissionKey),
    #[error("submission {submission} is {}, not open", state.as_str())]
    NotOpen {
        submission: SubmissionKey,
        state: State,
    },
    #[error("only a session's main agent takes up a submission")]
    NotMain,
    #[error("block `{block}` no longer waits on the person: {became}")]
    NoLongerWaits { block: String, became: String },
}

/// Records the person's answers and outcomes. A block answered or decided first elsewhere
/// keeps that answer, and the later reply to it is refused and reported.
///
/// # Errors
///
/// Yard Log is closed, or a reply names no block it can answer, or does not fit its block.
pub fn answer(log: &mut YardLog, replies: &[Reply], who: &Answering) -> Result<Answered, Refused> {
    answer_with(log, replies, who, &Facts::default())
}

/// Records the person's answers and outcomes as [`answer`] does, with what the caller learned
/// for an Assembly: once no block waits on the person, an approval that passes the gate ending
/// its station moves it on, and answers that name an earlier station send it back.
///
/// # Errors
///
/// As [`answer`].
pub fn answer_with(
    log: &mut YardLog,
    replies: &[Reply],
    who: &Answering,
    facts: &Facts,
) -> Result<Answered, Refused> {
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    let replies: Vec<Reply> = (replies.iter())
        .map(|reply| named(log, stationed(log, reply)))
        .collect();
    for reply in &replies {
        check(log, reply, who.channel)?;
    }
    let open: Vec<SubmissionKey> = query::open_submissions(log);
    let mut next = log.clone();
    let person = Actor::Person {
        name: who.name.clone(),
        email: who.email.clone(),
    };
    let mut act = None;
    let mut answered = Answered {
        revision: log.root.revision,
        recorded: Vec::new(),
        elsewhere: Vec::new(),
        completed: Vec::new(),
    };
    for reply in &replies {
        let (_, block) = next.block(reply.block).expect("checked");
        if let Some(first) = query::counted(&next, block) {
            answered.elsewhere.push((reply.block, first.channel));
            continue;
        }
        let act = act.get_or_insert_with(|| super::act(&mut next, who.at, person.clone()));
        let block = super::block_mut(&mut next, reply.block).expect("checked");
        block.responses.push(Response {
            key: ResponseKey::mint(),
            act: act.clone(),
            channel: who.channel,
            arrived: None,
            given: reply.given.clone(),
        });
        answered.recorded.push(reply.block);
    }
    if let Some(act) = act {
        answered.completed = complete(&mut next, &open, &act);
        crate::assembly::advance::settle(&mut next, &act, facts);
    }
    answered.revision = next.root.revision;
    *log = next;
    Ok(answered)
}

/// `reply`, naming the Assembly's current station where it rejects a block of a station and names
/// none, as one given in the terminal may: the Assembly stays where it is.
fn stationed(log: &YardLog, reply: &Reply) -> Reply {
    let mut reply = reply.clone();
    if let Given::Outcome {
        verdict: Verdict::Rejected,
        station: station @ None,
        ..
    } = &mut reply.given
        && log.station_of(reply.block).is_some()
        && let Some(current) = log.assembly().and_then(|assembly| assembly.current())
    {
        *station = Some(current.station.clone());
    }
    reply
}

/// `reply`, choosing the option of its question whose label its words name, but for the case of
/// their letters and the blanks around them, where it chooses none: the person's words stay
/// beside the option, which every reader of the answer then takes as chosen.
fn named(log: &YardLog, mut reply: Reply) -> Reply {
    let Given::Answer {
        chosen,
        words: Some(words),
        ..
    } = &mut reply.given
    else {
        return reply;
    };
    let Some(Body::Question(question)) = (log.block(reply.block)).map(|(_, b)| &b.current().body)
    else {
        return reply;
    };
    let said = words.trim().to_lowercase();
    let label = (question.options.iter())
        .map(|option| &option.label)
        .find(|label| label.trim().to_lowercase() == said);
    if chosen.is_empty()
        && let Some(label) = label
    {
        chosen.push(label.clone());
    }
    reply
}

/// Records as answered each of `open` that the answers just given completed.
fn complete(log: &mut YardLog, open: &[SubmissionKey], act: &Act) -> Vec<SubmissionKey> {
    let done: Vec<SubmissionKey> = open
        .iter()
        .copied()
        .filter(|key| {
            log.submission(*key)
                .is_some_and(|s| query::state_of(log, s) == State::Answered)
        })
        .collect();
    for submission in &mut log.root.submissions {
        if done.contains(&submission.key) {
            submission.changes.push(Change {
                what: Happened::Answered,
                act: act.clone(),
                arrived: None,
            });
        }
    }
    done
}

fn check(log: &YardLog, reply: &Reply, channel: Channel) -> Result<(), Refused> {
    let (_, block) = log
        .block(reply.block)
        .ok_or(Refused::NoBlock(reply.block))?;
    let invalid = |message: &str| Refused::Invalid {
        block: block.id.to_string(),
        message: message.to_owned(),
    };
    match (&block.current().body, &reply.given) {
        (Body::Question(question), Given::Answer { chosen, words, .. }) => {
            if chosen
                .iter()
                .any(|label| !question.options.iter().any(|o| &o.label == label))
            {
                return Err(invalid(
                    "a chosen label is not one of the question's options",
                ));
            }
            if chosen.len() > 1 && !question.multiple {
                return Err(invalid("the question takes one option"));
            }
            if chosen.is_empty() && words.is_none() {
                return Err(invalid(
                    "an answer chooses an option or gives the person's own words",
                ));
            }
            Ok(())
        }
        (
            Body::Approval(_) | Body::Plan(_),
            Given::Outcome {
                verdict,
                reason,
                station,
            },
        ) => {
            // The page asks for the reason; the terminal's own dialog may give none.
            if *verdict == Verdict::Rejected && reason.is_none() && channel != Channel::Terminal {
                return Err(invalid("a rejection gives the person's reason"));
            }
            match station {
                Some(station) => {
                    rejection_station(log, reply.block, (*verdict, reason.as_ref()), station)
                        .map_err(|message| invalid(&message))
                }
                None => Ok(()),
            }
        }
        (body, _) if !body.kind().is_asked() => Err(invalid(
            "only a question, an approval or a plan is answered or decided",
        )),
        (Body::Question(_), _) => Err(invalid("a question takes an answer, not an outcome")),
        _ => Err(invalid(
            "an approval or a plan takes an outcome, not an answer",
        )),
    }
}

/// Refuses a station named by an outcome that is not a rejection of an Assembly's block, or
/// that is neither the block's station, one before it nor the Assembly's own, where it stays, a
/// rejection that sends a sub-assembly back to Intent or Specify, and a rejection with no reason
/// that sends the Assembly back.
fn rejection_station(
    log: &YardLog,
    block: BlockKey,
    (verdict, reason): (Verdict, Option<&String>),
    station: &StationId,
) -> Result<(), String> {
    let Some(assembly) = log.assembly() else {
        return Err("only a rejection of an Assembly's block names a station".to_owned());
    };
    if verdict != Verdict::Rejected {
        return Err("only a rejection names the station the Assembly goes to".to_owned());
    }
    let line = &assembly.line;
    let own = log
        .station_of(block)
        .and_then(|own| line.station(own))
        .map(|(at, _)| at);
    let named = line.station(station).map(|(at, _)| at);
    let current = (assembly.current())
        .and_then(|cycle| line.station(&cycle.station))
        .map(|(at, _)| at);
    let back = named.zip(current).is_some_and(|(named, at)| named < at);
    if back && named.is_some_and(|named| returns::kept_from(log, named, false)) {
        return Err(Unreturned::SubAssembly {
            to: station.clone(),
        }
        .to_string());
    }
    if back && reason.is_none_or(|reason| reason.trim().is_empty()) {
        return Err(
            "a rejection that sends the Assembly back gives the person's reason".to_owned(),
        );
    }
    match (own, named) {
        (Some(own), Some(named)) if named <= own || Some(named) == current => Ok(()),
        (Some(own), _) => Err(format!(
            "a rejection sends the Assembly to the block's station or one before it: {}",
            words(&line.stations[..=own])
        )),
        (None, _) => Err("the block's stage belongs to no station".to_owned()),
    }
}

/// Withdraws an open submission, leaving its blocks unanswered.
///
/// # Errors
///
/// Yard Log holds no such submission, or it is not open.
pub fn withdraw(
    log: &mut YardLog,
    key: SubmissionKey,
    agent: Agent,
    at: Time,
) -> Result<u64, Refused> {
    withdraw_with(log, key, agent, at, &Facts::default())
}

/// Withdraws an open submission as [`withdraw`] does, with what the caller learned for an
/// Assembly: where nothing waits on the person any more, the Assembly moves as their answers say,
/// as it does once they answer the last block that waited.
///
/// # Errors
///
/// As [`withdraw`].
pub fn withdraw_with(
    log: &mut YardLog,
    key: SubmissionKey,
    agent: Agent,
    at: Time,
    facts: &Facts,
) -> Result<u64, Refused> {
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    must_be_open(log, key)?;
    let act = super::act(log, at, Actor::Agent(agent));
    push(log, key, Happened::Withdrawn, act.clone());
    crate::assembly::advance::settle(log, &act, facts);
    Ok(log.root.revision)
}

/// Lets the main agent of another session take up an open submission, which from then on
/// counts as sent by it. Whether its sender has stopped is the caller's to know.
///
/// # Errors
///
/// The agent is a subagent, or the submission is not open.
pub fn take_up(
    log: &mut YardLog,
    key: SubmissionKey,
    agent: Agent,
    at: Time,
) -> Result<u64, Refused> {
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    if !agent.is_main() {
        return Err(Refused::NotMain);
    }
    must_be_open(log, key)?;
    let act = super::act(log, at, Actor::Agent(agent));
    push(log, key, Happened::TakenUp, act);
    Ok(log.root.revision)
}

/// Closes Yard Log, withdrawing every open submission.
///
/// # Errors
///
/// Yard Log is closed already.
pub fn close(log: &mut YardLog, agent: Agent, at: Time) -> Result<u64, Refused> {
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    let act = super::act(log, at, Actor::Agent(agent));
    withdraw_open(log, &act);
    log.root.closed = Some(act);
    Ok(log.root.revision)
}

/// Withdraws every open submission with `act`, as a close does.
pub(super) fn withdraw_open(log: &mut YardLog, act: &Act) {
    for key in query::open_submissions(log) {
        push(log, key, Happened::Withdrawn, act.clone());
    }
}

fn must_be_open(log: &YardLog, key: SubmissionKey) -> Result<(), Refused> {
    let submission = log.submission(key).ok_or(Refused::NoSubmission(key))?;
    match query::state_of(log, submission) {
        State::Open => Ok(()),
        state => Err(Refused::NotOpen {
            submission: key,
            state,
        }),
    }
}

fn push(log: &mut YardLog, key: SubmissionKey, what: Happened, act: Act) {
    let submission = log
        .root
        .submissions
        .iter_mut()
        .find(|s| s.key == key)
        .expect("checked");
    submission.changes.push(Change {
        what,
        act,
        arrived: None,
    });
}
