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
    /// The T3 delegate each linked session's main agent is, with the directory it was launched
    /// from, by its session key.
    delegates: BTreeMap<String, (Delegate, String)>,
}

impl Lineage {
    /// The lineage that `~/.yard/continuations.json`, a JSON object of each continuing session's
    /// key and the session it continues, and `~/.yard/delegates.json` hold. Bytes that hold no
    /// such object hold no continuation, and an entry whose value is not text is passed over.
    #[must_use]
    pub fn read(continuations: Option<&[u8]>, delegates: Option<&[u8]>) -> Self {
        let links = continuations.and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
        let links = links.as_ref().and_then(Value::as_object);
        Self {
            continued: links
                .into_iter()
                .flatten()
                .filter_map(|(next, ended)| Some((next.clone(), ended.as_str()?.to_owned())))
                .collect(),
            delegates: delegate::linked(delegates),
        }
    }

    /// What is known of the launch of `agent`'s session's main agent, where that is a T3 delegate:
    /// of its session, or of the one it continues.
    #[must_use]
    pub fn delegate(&self, agent: &Agent) -> Option<&Delegate> {
        self.link(agent).map(|(delegate, _)| delegate)
    }

    /// The launchers up the chain of `agent`'s session, the nearest first, each with the directory
    /// it made the launch in. The chain ends before a session that is in it already, as only a
    /// file edited by hand holds one.
    #[must_use]
    pub fn launchers(&self, agent: &Agent) -> Vec<(&Agent, &str)> {
        let mut launchers: Vec<(&Agent, &str)> = Vec::new();
        let mut launched = agent;
        while let Some((delegate, dir)) = self.link(launched)
            && let Some(launcher) = &delegate.launcher
        {
            let is_its = |met: &Agent| met.host == launcher.host && met.session == launcher.session;
            if is_its(agent) || launchers.iter().any(|(met, _)| is_its(met)) {
                break;
            }
            launchers.push((launcher, dir));
            launched = launcher;
        }
        launchers
    }

    fn link(&self, agent: &Agent) -> Option<&(Delegate, String)> {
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
    /// same subagent or both the main agent, whatever type either names; or are both none.
    #[must_use]
    pub fn same<'a>(
        &self,
        left: impl Into<Option<&'a Agent>>,
        right: impl Into<Option<&'a Agent>>,
    ) -> bool {
        let (left, right) = match (left.into(), right.into()) {
            (Some(left), Some(right)) => (left, right),
            (left, right) => return left == right,
        };
        left.host == right.host
            && left.subagent.as_ref().map(|sub| &sub.id)
                == right.subagent.as_ref().map(|sub| &sub.id)
            && (left.session == right.session
                || self.first(&left.host, &left.session) == self.first(&right.host, &right.session))
    }
}
