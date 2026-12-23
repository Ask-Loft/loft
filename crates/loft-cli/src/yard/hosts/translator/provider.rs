//! What a provider declares of its host, and the fields every event made for it holds.

use std::fmt::Display;

use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::session::adapter::FORMAT;

use crate::machine::version::VERSION;
use crate::yard::session::event::agent_event;

/// A host as its adapter declares it. The adapter names the host itself: whatever a hook says
/// of its host names no one.
pub struct Provider {
    /// The host identifier every agent, event and briefing of the provider is recorded under.
    pub host: &'static str,
    /// What a person calls the host.
    pub name: &'static str,
    /// The variable in which its shell calls find their session's id, where the host sets one.
    pub session_variable: Option<&'static str>,
    /// The kinds of events its hooks let the translator make.
    pub events: &'static [&'static str],
    /// The usage counters its host reports.
    pub usage: &'static [&'static str],
    /// Whether the adapter answers the host's own question dialogs through Yard Log.
    pub native_questions: bool,
    /// Whether the adapter presents the host's own plans through Yard Log.
    pub native_plans: bool,
    /// Whether the host's tasks become tasks of Yard Log.
    pub task_mirroring: bool,
    /// What a call's id says of the hooks of its turn that give it.
    pub call_ids: CallIds,
}

/// What it says of two hooks of one turn that they give one id for their call.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CallIds {
    /// They tell of one call, however often and in whatever order the host's hooks tell of it, so
    /// that a call that begins again is no other.
    OneCall,
    /// The host tells of each start once, and may give the id of a call to another after it.
    MayRecur,
}

/// The tokens of one model request, each counter only where the host reports it.
#[derive(Clone, Copy, Default)]
pub struct Counters {
    pub input: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub output: Option<u64>,
}

impl Counters {
    /// The counters of requests by what their host counted: its `input` whole, what of that was read from
    /// the cache and written to it, and its output. The input that is told of is what no cache held, which
    /// only all three tell. None where more of the input was cached than there was.
    pub fn uncached(self) -> Option<Self> {
        let (read, write) = (self.cache_read, self.cache_write);
        let fresh = match self.input {
            Some(input) => Some(input.checked_sub(read.unwrap_or(0) + write.unwrap_or(0))?),
            None => None,
        };
        Some(Self {
            input: fresh.filter(|_| read.is_some() && write.is_some()),
            ..self
        })
    }
}

impl Provider {
    /// The adapter's descriptor. What a call consults is classified here, for every provider.
    pub fn descriptor(&self) -> Value {
        json!({"format": FORMAT, "version": VERSION, "capabilities": {
            "events": self.events, "usage": self.usage,
            "nativeQuestions": self.native_questions, "nativePlans": self.native_plans,
            "taskMirroring": self.task_mirroring, "consults": true,
        }})
    }

    /// An event's `tokens`: each counter the provider declares and `counters` gives. One it lacks
    /// is left out, never reported as zero.
    pub fn tokens(&self, counters: &Counters) -> Value {
        let given = [
            ("input", counters.input),
            ("cacheRead", counters.cache_read),
            ("cacheWrite", counters.cache_write),
            ("output", counters.output),
        ];
        given
            .into_iter()
            .filter(|(name, _)| self.usage.contains(name))
            .filter_map(|(name, count)| Some((name.to_owned(), json!(count?))))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }
}

/// An event of `kind` of `agent` in `dir` at `at`, during `turn` where there is one: the fields
/// every event of an adapter holds.
pub fn event(
    kind: &str,
    agent: &Agent,
    dir: &str,
    turn: Option<&str>,
    at: impl Display + Copy,
) -> Value {
    let mut event = agent_event(agent, dir, kind, at);
    if let Some(turn) = turn {
        event["turn"] = json!(turn);
    }
    event
}
