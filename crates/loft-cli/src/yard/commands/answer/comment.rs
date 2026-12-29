//! The person's comment on a block that waits on them (the Feature "Comment on a block that
//! waits"), recorded for them, by git's `user.name` and `user.email`, with the channel it came
//! on, at a revision of its own. The block goes on waiting, so the comment passes no gate and
//! moves no Assembly; a block that no longer waits takes none, and the refusal says why.

use serde_json::Value;
use yardlog::write::respond::{self, Answering};
use yardlog::{Actor, Channel};

use super::block_named;
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::commands::change::refusal;
use crate::yard::failure::{self, Failure};
use crate::yard::page::render;

/// Records the person's comment `text` on the block `named`, by its id or its key, given on
/// `channel`, and gives the result's fields with the comment made, as `comment`.
pub fn record(
    branch: &Branch,
    named: &str,
    text: &str,
    channel: Channel,
) -> Result<Value, Failure> {
    let (name, email) = branch.person()?;
    let at = crate::yard::now()?;
    let settler = Actor::Person {
        name: name.clone(),
        email: email.clone(),
    };
    let held = branch.open(at, || Ok(settler))?;
    branch.refuse_if_merged(&held)?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let at = crate::yard::now().map_err(Unapplied::Failed)?;
        let who = Answering {
            at,
            name,
            email,
            channel,
        };
        let block = block_named(&log, named).ok_or_else(|| {
            let message = format!("Yard Log holds no block `{named}`");
            Unapplied::Refused(failure::error("no-block", &message))
        })?;
        let commented = respond::comment(&mut log, block, text, &who)
            .map_err(|refused| Unapplied::Refused(refusal(&refused)))?;
        let made = log.block(block).and_then(|(_, held)| {
            let made = held
                .comments
                .iter()
                .find(|made| made.key == commented.key)?;
            Some(render::comment_on(held, made))
        });
        Ok((log, (commented.revision, made)))
    })?;
    match applied {
        Ok((revision, made)) => {
            let mut fields = branch.fields(revision);
            fields["comment"] = made.unwrap_or_default();
            Ok(fields)
        }
        Err(error) => Err(branch.refused(&branch.store.read()?, vec![error])),
    }
}
