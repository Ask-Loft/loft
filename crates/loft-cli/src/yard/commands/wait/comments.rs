//! The person's comments that a wait returns (the Feature "Comment on a block that waits"): each
//! comment on the submission's blocks, once to each agent. The machine keeps the comments
//! returned to each agent in `~/.yard/comments.json`, by submission and by agent, the agent named
//! as the first session of its chain counts it, so that a session that continues another is not
//! given again what that one was given. A submission that no longer waits is forgotten there by
//! the wait that sees it end, or else by the next wait on its Yard Log that returns a comment. A
//! failure of the machine's files returns no comment at that look, and the next look tries again.

use serde_json::{Map, Value, json};
use yardlog::log::{Block, Comment, Submission};
use yardlog::query::{self, State};
use yardlog::{Agent, CommentKey, SubmissionKey, YardLog};
use yardlog_store::home::{Home, HomeFile};

use crate::yard::caller::Continuations;
use crate::yard::failure::Failure;
use crate::yard::home_json;
use crate::yard::page::render;

/// What one wait returns of the person's comments on its submission.
pub struct Comments<'a> {
    home: &'a Home,
    submission: SubmissionKey,
    /// The comments the last look found, so that the machine's file is read only once another
    /// comes.
    seen: Vec<CommentKey>,
}

impl<'a> Comments<'a> {
    pub const fn new(home: &'a Home, submission: SubmissionKey) -> Self {
        Self {
            home,
            submission,
            seen: Vec::new(),
        }
    }

    /// The comments made on `found`'s blocks since it was sent that no wait returned to `agent`
    /// yet, each with its block, in the order made: recorded now as returned to it. None where the
    /// machine's files cannot be read or written, so that the next look tries again.
    pub fn unreturned(&mut self, log: &YardLog, found: &Submission, agent: &Agent) -> Vec<Value> {
        let made = made(log, found);
        let keys: Vec<CommentKey> = made.iter().map(|(_, made)| made.key).collect();
        if keys == self.seen {
            return Vec::new();
        }
        // The agent as the first session of its chain counts it: its session's key, and its
        // subagent id or `main`.
        let Ok(continuations) = Continuations::read(Some(self.home)) else {
            return Vec::new();
        };
        let identity = continuations.identity(agent);
        let reader = format!("{}/{}", identity.session_key(), identity.within());
        let Ok(fresh) = self.take(&reader, &keys, &ended(log)) else {
            return Vec::new();
        };
        self.seen = keys;
        (made.into_iter())
            .filter(|(_, made)| fresh.contains(&made.key))
            .map(|(block, made)| render::comment_on(block, made))
            .collect()
    }

    /// Of the comments `made`, those not yet returned to `reader`, recorded now as returned; the
    /// submissions `ended` are forgotten in the same write.
    fn take(
        &self,
        reader: &str,
        made: &[CommentKey],
        ended: &[String],
    ) -> Result<Vec<CommentKey>, Failure> {
        let mut fresh = Vec::new();
        let own = self.submission.to_string();
        self.home.update(HomeFile::Comments, |bytes| {
            let mut all = home_json::object(bytes.as_deref());
            let kept = all.len();
            all.retain(|submission, _| !ended.contains(submission));
            let forgot = all.len() < kept;
            fresh = returned(&mut all, &own, reader, made);
            (forgot || !fresh.is_empty()).then(|| home_json::ordered(&all))
        })?;
        Ok(fresh)
    }

    /// Forgets the comments returned on `found`, which no longer waits on the person, where any
    /// was made on it. Only what is kept is lost where it cannot be forgotten.
    pub fn forget(&self, log: &YardLog, found: &Submission) {
        if made(log, found).is_empty() {
            return;
        }
        let _ = self.home.update(HomeFile::Comments, |bytes| {
            let mut all = home_json::object(bytes.as_deref());
            all.remove(&self.submission.to_string())?;
            Some(home_json::ordered(&all))
        });
    }
}

/// Of the comments `made` on the submission `own`, those `all` does not record as returned to
/// `reader`, recorded there now as returned.
fn returned(
    all: &mut Map<String, Value>,
    own: &str,
    reader: &str,
    made: &[CommentKey],
) -> Vec<CommentKey> {
    let mut returned = (all.get(own))
        .map(|readers| home_json::strings(&readers[reader]))
        .unwrap_or_default();
    let fresh: Vec<CommentKey> = (made.iter().copied())
        .filter(|key| !returned.contains(&key.to_string()))
        .collect();
    if fresh.is_empty() {
        return fresh;
    }
    returned.extend(fresh.iter().map(ToString::to_string));
    let readers = (all.entry(own)).or_insert_with(|| Value::Object(Map::new()));
    if !readers.is_object() {
        *readers = Value::Object(Map::new());
    }
    readers[reader] = json!(returned);
    fresh
}

/// The keys of the submissions of `log` that no longer wait on the person.
fn ended(log: &YardLog) -> Vec<String> {
    (log.root.submissions.iter())
        .filter(|submission| query::state_of(log, submission) != State::Open)
        .map(|submission| submission.key.to_string())
        .collect()
}

/// The comments made on `found`'s blocks since it was sent, each with its block, in the order
/// made. A block sent again keeps the comments made on it before: only those made since this
/// submission was sent are its own.
fn made<'a>(log: &'a YardLog, found: &Submission) -> Vec<(&'a Block, &'a Comment)> {
    let sent = found.changes.first().map(|send| send.act.when());
    (found.blocks.iter())
        .filter_map(|key| log.block(*key).map(|(_, block)| block))
        .flat_map(|block| (block.ordered_comments().into_iter()).map(move |made| (block, made)))
        .filter(|(_, made)| sent < Some(made.act.when()))
        .collect()
}
