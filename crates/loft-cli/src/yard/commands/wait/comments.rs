//! The person's comments that a wait returns (the Feature "Comment on a block that waits"): each
//! comment on the submission's blocks, once to each agent. The machine keeps the comments
//! returned to each agent in `~/.yard/comments.json`, by submission and by agent, the agent named
//! as the first session of its chain counts it, so that a session that continues another is not
//! given again what that one was given; a submission that no longer waits is forgotten there.

use serde_json::{Map, Value, json};
use yardlog::log::{Block, Comment, Submission};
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

    /// The comments on `found`'s blocks that no wait returned to `agent` yet, each with its
    /// block, in the order made: recorded now as returned to it.
    pub fn unreturned(
        &mut self,
        log: &YardLog,
        found: &Submission,
        agent: &Agent,
    ) -> Result<Vec<Value>, Failure> {
        let made: Vec<(&Block, &Comment)> = (found.blocks.iter())
            .filter_map(|key| log.block(*key).map(|(_, block)| block))
            .flat_map(|block| (block.ordered_comments().into_iter()).map(move |made| (block, made)))
            .collect();
        let keys: Vec<CommentKey> = made.iter().map(|(_, made)| made.key).collect();
        if keys == self.seen {
            return Ok(Vec::new());
        }
        // The agent as the first session of its chain counts it: its session's key, and its
        // subagent id or `main`.
        let identity = Continuations::read(Some(self.home))?.identity(agent);
        let reader = format!("{}/{}", identity.session_key(), identity.within());
        let fresh = self.take(&reader, &keys)?;
        self.seen = keys;
        Ok((made.into_iter())
            .filter(|(_, made)| fresh.contains(&made.key))
            .map(|(block, made)| render::comment_on(block, made))
            .collect())
    }

    /// Of the comments `made`, those not yet returned to `reader`, recorded now as returned.
    fn take(&self, reader: &str, made: &[CommentKey]) -> Result<Vec<CommentKey>, Failure> {
        let mut fresh = Vec::new();
        self.home.update(HomeFile::Comments, |bytes| {
            let mut all = home_json::object(bytes.as_deref());
            let readers = all
                .entry(self.submission.to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !readers.is_object() {
                *readers = Value::Object(Map::new());
            }
            let mut returned = readers[reader].as_array().cloned().unwrap_or_default();
            fresh = (made.iter().copied())
                .filter(|key| !returned.contains(&json!(key.to_string())))
                .collect();
            if fresh.is_empty() {
                return None;
            }
            returned.extend(fresh.iter().map(|key| json!(key.to_string())));
            readers[reader] = Value::Array(returned);
            Some(home_json::ordered(&all))
        })?;
        Ok(fresh)
    }

    /// Forgets the comments returned on the submission, which no longer waits on the person. Only
    /// what is kept is lost where it cannot be forgotten.
    pub fn forget(&self) {
        let _ = self.home.update(HomeFile::Comments, |bytes| {
            let mut all = home_json::object(bytes.as_deref());
            all.remove(&self.submission.to_string())?;
            Some(home_json::ordered(&all))
        });
    }
}
