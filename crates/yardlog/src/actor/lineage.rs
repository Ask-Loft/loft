//! The chains of continuations a machine records: a session that continues another, as after
//! `/clear` or a resume, counts as the first session of its chain wherever Yard compares agents,
//! for the submissions it sent, the revision it last read, the stages it owns and the tasks
//! assigned to it. Every Act still keeps the session id that made it. Beside them stand the T3
//! delegates the machine records, each by the session it is the main agent of.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::Agent;
use crate::actor::delegate::{self, Delegate};
use crate::actor::identity::{SessionKey, session_key};

/// The longest chain of continuations followed, against a cycle in a file edited by hand.
const LONGEST_CHAIN: usize = 64;

/// What a machine records of how its sessions came to be.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lineage {
    /// Each continuing session, by its session key, and the session it continues.
    continued: BTreeMap<String, String>,
    /// The T3 delegate each linked session's main agent is, by its session key.
    delegates: BTreeMap<String, Delegate>,
}

impl Lineage {
    /// The lineage `~/.yard/continuations.json` holds: a JSON object of each continuing session's
    /// key and the session it continues. Bytes that hold no such object hold no continuation,
    /// and an entry whose value is not text is passed over.
    #[must_use]
    pub fn read(bytes: Option<&[u8]>) -> Self {
        let Some(Value::Object(links)) = bytes.and_then(|bytes| serde_json::from_slice(bytes).ok())
        else {
            return Self::default();
        };
        Self {
            continued: links
                .into_iter()
                .filter_map(|(next, ended)| Some((next, ended.as_str()?.to_owned())))
                .collect(),
            delegates: BTreeMap::new(),
        }
    }

    /// The lineage with the T3 delegates `~/.yard/delegates.json` links.
    #[must_use]
    pub fn with_delegates(mut self, bytes: Option<&[u8]>) -> Self {
        self.delegates = delegate::linked(bytes);
        self
    }

    /// What is known of the launch of `agent`'s session's main agent, where that is a T3 delegate:
    /// of its session, or of the one it continues.
    #[must_use]
    pub fn delegate(&self, agent: &Agent) -> Option<&Delegate> {
        let of = |session: &str| self.delegates.get(&session_key(&agent.host, session));
        of(&agent.session).or_else(|| {
            let chain = self.chain(&agent.host, &agent.session);
            chain.iter().find_map(|session| of(session))
        })
    }

    /// The first session of the chain the host's `session` belongs to.
    #[must_use]
    pub fn first(&self, host: &str, session: &str) -> String {
        let first = self.chain(host, session).pop();
        first.unwrap_or_else(|| session.to_owned())
    }

    /// The sessions that the host's `session` continues, the latest first: none where it continues
    /// none.
    #[must_use]
    pub fn chain(&self, host: &str, session: &str) -> Vec<String> {
        let mut chain: Vec<String> = Vec::new();
        while chain.len() < LONGEST_CHAIN {
            let current = chain.last().map_or(session, String::as_str);
            match self.continued.get(&session_key(host, current)) {
                Some(earlier) if earlier != session => chain.push(earlier.clone()),
                _ => break,
            }
        }
        chain
    }

    /// The session that continues the host's `session`, where one does.
    #[must_use]
    pub fn continued_by(&self, host: &str, session: &str) -> Option<String> {
        self.continued
            .iter()
            .filter(|(_, ended)| ended.as_str() == session)
            .map(|(next, _)| SessionKey::parse(next))
            .find(|next| next.host() == host)
            .map(|next| next.session().to_owned())
    }

    /// Whether `left` and `right` are one agent: of one host, of sessions of one chain, and the
    /// same subagent or both the main agent, whatever type either names.
    #[must_use]
    pub fn same(&self, left: &Agent, right: &Agent) -> bool {
        left.host == right.host
            && left.subagent.as_ref().map(|sub| &sub.id)
                == right.subagent.as_ref().map(|sub| &sub.id)
            && (left.session == right.session
                || self.first(&left.host, &left.session) == self.first(&right.host, &right.session))
    }

    /// Whether `left` and `right` are the same agent, as [`Self::same`] reads it, or are both
    /// none.
    #[must_use]
    pub fn same_or_none(&self, left: Option<&Agent>, right: Option<&Agent>) -> bool {
        match (left, right) {
            (Some(left), Some(right)) => self.same(left, right),
            (None, None) => true,
            _ => false,
        }
    }
}
