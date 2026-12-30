//! The person's comment on a block that waits on them (the Feature "Comment on a block that
//! waits"): their words without a verdict, recorded with their Act at a revision of its own. The
//! block goes on waiting, and its submission stays open; a block that no longer waits takes none.

use super::{Answering, Refused};
use crate::actor::act::{Actor, Channel};
use crate::log::{Block, Comment, Given, YardLog};
use crate::query::{self, State};
use crate::record::keys::{BlockKey, CommentKey};

/// What commenting recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commented {
    pub revision: u64,
    pub key: CommentKey,
}

/// Records the person's comment `text` on `block`, which must wait on them.
///
/// # Errors
///
/// Yard Log is closed, holds no such block, the block is no question, approval or plan, the
/// comment is blank, or the block no longer waits on the person, which the refusal says why.
pub fn comment(
    log: &mut YardLog,
    block: BlockKey,
    text: &str,
    who: &Answering,
) -> Result<Commented, Refused> {
    if log.is_closed() {
        return Err(Refused::Closed);
    }
    let (_, found) = log.block(block).ok_or(Refused::NoBlock(block))?;
    let invalid = |message: &str| Refused::Invalid {
        block: found.id.to_string(),
        message: message.to_owned(),
    };
    if !found.kind.is_asked() {
        return Err(invalid(
            "only a question, an approval or a plan takes a comment",
        ));
    }
    if text.trim().is_empty() {
        return Err(invalid("a comment gives the person's words"));
    }
    if !query::waits(log, found) {
        return Err(Refused::NoLongerWaits {
            block: found.id.to_string(),
            became: became(log, found),
        });
    }
    let person = Actor::Person {
        name: who.name.clone(),
        email: who.email.clone(),
    };
    let act = super::super::act(log, who.at, person);
    let key = CommentKey::mint();
    let held = super::super::block_mut(log, block).expect("checked");
    held.comments.push(Comment {
        key,
        act,
        channel: who.channel,
        arrived: None,
        text: text.to_owned(),
    });
    Ok(Commented {
        revision: log.root.revision,
        key,
    })
}

/// What became of a block that no longer waits on the person.
fn became(log: &YardLog, block: &Block) -> String {
    if let Some(first) = query::counted(log, block) {
        let done = match &first.given {
            Given::Answer { .. } => "answered",
            Given::Outcome { verdict, .. } => verdict.as_str(),
        };
        let place = match first.channel {
            Channel::Page => "on the page",
            Channel::Terminal => "in the terminal",
        };
        return format!("it was {done} {place} first");
    }
    let latest = (log.root.submissions.iter())
        .rev()
        .find(|submission| submission.blocks.contains(&block.key));
    match latest.map(|last| query::state_of(log, last)) {
        Some(State::Withdrawn) => "its submission was withdrawn".to_owned(),
        Some(State::Answered | State::Open) => "it was answered".to_owned(),
        None => "it was never sent to the person".to_owned(),
    }
}
