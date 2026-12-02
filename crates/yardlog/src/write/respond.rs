//! The person's answers and outcomes, and the changes of a submission's state and of Yard Log's
//! that agents make: withdrawing a submission, taking one up, and closing Yard Log.

use crate::actor::act::{Act, Actor, Agent, Channel, Time};
use crate::log::query::State;
use crate::log::{Change, Given, Happened, Response, YardLog};
use crate::record::body::{Body, Verdict};
use crate::record::keys::{BlockKey, ResponseKey, SubmissionKey};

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
}

/// Brings Yard Log in an older format up to the one this `loft` writes, as one Act of
/// `actor`, and gives the format it was in; nothing where it is already current.
pub fn upgrade(log: &mut YardLog, at: Time, actor: Actor) -> Option<crate::Format> {
    let from = upgrade_format(log)?;
    log.act(at, actor);
    Some(from)
}

/// Brings Yard Log in an older format up to the one this `loft` writes, and gives the format
/// it was in, within a change whose own Act records it, as a write's does; nothing where it
/// is already current.
pub fn upgrade_format(log: &mut YardLog) -> Option<crate::Format> {
    let from = log.root.format;
    (from < crate::Format::CURRENT).then(|| {
        log.root.format = crate::Format::CURRENT;
        from
    })
}

/// Records the person's answers and outcomes. A block answered or decided first elsewhere
/// keeps that answer, and the later reply to it is refused and reported.
///
/// # Errors
///
/// Yard Log is closed, or a reply names no block it can answer, or does not fit its block.
pub fn answer(log: &mut YardLog, replies: &[Reply], who: &Answering) -> Result<Answered, Refused> {
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    for reply in replies {
        check(log, reply, who.channel)?;
    }
    let open: Vec<SubmissionKey> = log.open_submissions();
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
    for reply in replies {
        let (_, block) = next.block(reply.block).expect("checked");
        if let Some(first) = next.counted(block) {
            answered.elsewhere.push((reply.block, first.channel));
            continue;
        }
        let act = act.get_or_insert_with(|| next.act(who.at, person.clone()));
        let block = next.block_mut(reply.block).expect("checked");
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
    }
    answered.revision = next.root.revision;
    *log = next;
    Ok(answered)
}

/// Records as answered each of `open` that the answers just given completed.
fn complete(log: &mut YardLog, open: &[SubmissionKey], act: &Act) -> Vec<SubmissionKey> {
    let done: Vec<SubmissionKey> = open
        .iter()
        .copied()
        .filter(|key| {
            log.submission(*key)
                .is_some_and(|s| log.state_of(s) == State::Answered)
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
        (Body::Approval(_) | Body::Plan(_), Given::Outcome { verdict, reason }) => {
            // The page asks for the reason; the terminal's own dialog may give none.
            if *verdict == Verdict::Rejected && reason.is_none() && channel != Channel::Terminal {
                return Err(invalid("a rejection gives the person's reason"));
            }
            Ok(())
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
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    must_be_open(log, key)?;
    let act = log.act(at, Actor::Agent(agent));
    push(log, key, Happened::Withdrawn, act);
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
    let act = log.act(at, Actor::Agent(agent));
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
    let open = log.open_submissions();
    let act = log.act(at, Actor::Agent(agent));
    for key in open {
        push(log, key, Happened::Withdrawn, act.clone());
    }
    log.root.closed = Some(act);
    Ok(log.root.revision)
}

fn must_be_open(log: &YardLog, key: SubmissionKey) -> Result<(), Refused> {
    let submission = log.submission(key).ok_or(Refused::NoSubmission(key))?;
    match log.state_of(submission) {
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
