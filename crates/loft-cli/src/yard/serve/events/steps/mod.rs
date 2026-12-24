//! The steps of each task of an Assembly (the Feature "See the steps of a task"): the study before
//! its first change, each stretch of changes and each stretch of checks, worked out from a
//! session's events as its totals are counted, and again from its event log as the page server
//! rebuilds the session. Each model request made for a task is kept as a [`Turn`] with what it
//! did: the tools it called, whether one edited a file and the checks it ran. A group of requests that a
//! host counts together is one turn, with everything done since its agent's turn began. `told` then joins
//! each agent's turns into steps as a page asks for them.

mod pace;
mod told;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use yardlog::Time;
use yardlog::session::usage::Counts;

use crate::yard::home_json::strings;
use crate::yard::session::consult::checker;
use crate::yard::session::event::{Event, Who};
use pace::{Kept, Pace, Span};

pub use told::{Asked, Told};

/// The `loft` subcommands that check the specification.
const LOFT_CHECKS: &[&str] = &["check", "verify"];

/// A host may reuse a call id. Pair it with its recorded start second.
type Started = (String, u64);
type Evidence = BTreeMap<Started, Vec<Started>>;

/// What one tool call did, as its start or its shell command says it.
#[derive(Debug, Clone, Default)]
struct Did {
    edits: bool,
    calls: Vec<Started>,
    checks: bool,
    programs: BTreeSet<String>,
}

impl Did {
    /// What the tool call whose start is `event` does.
    fn started(event: &Event) -> Self {
        let edits = event.posted["edits"]
            .as_array()
            .is_some_and(|classes| !classes.is_empty());
        let checks = event.posted["shellWork"] == "check"
            || (event.loft().iter()).any(|run| LOFT_CHECKS.contains(&run.as_str()));
        Self {
            calls: event
                .call()
                .filter(|_| edits || event.posted["shellWork"].is_string())
                .map(|id| (id.to_owned(), event.at.unix_seconds()))
                .into_iter()
                .collect(),
            edits,
            checks,
            programs: BTreeSet::new(),
        }
    }

    /// What the shell command of the `shell` event `event` ran that checks.
    fn ran(event: &Event) -> Self {
        let programs: BTreeSet<String> = (event.programs().iter())
            .filter_map(|program| checker(program))
            .map(str::to_owned)
            .collect();
        Self {
            calls: Vec::new(),
            edits: false,
            checks: !programs.is_empty(),
            programs,
        }
    }

    fn add(&mut self, other: Self) {
        self.calls.extend(other.calls);
        self.edits |= other.edits;
        self.checks |= other.checks;
        self.programs.extend(other.programs);
    }
}

/// One model request, a group of them or a compaction, made for a task, with what its tools did.
#[derive(Debug, Clone)]
struct Turn {
    who: Who,
    span: Span,
    /// When the last of the tools it called ended, or the request where it called none.
    until: Time,
    tokens: Counts,
    /// How many model requests it is: none where a group's host does not say.
    requests: Option<u64>,
    tools: Vec<String>,
    did: Did,
}

/// The turns a session's agents made for each task, by the task's key, and where each agent is.
#[derive(Debug, Default)]
pub struct Steps {
    turns: BTreeMap<String, Vec<Turn>>,
    paces: HashMap<Who, Pace>,
    edits: HashMap<Who, Evidence>,
}

impl Steps {
    /// Takes `event` in, made for the task `task` where its agent had one active.
    pub fn take(&mut self, event: &Event, task: Option<&str>) {
        match event.kind.as_str() {
            "turn.start" | "subagent.start" => {
                let pace = self.paces.entry(event.who.clone()).or_default();
                pace.begins(event.at);
            }
            "turn.end" => {
                if let Some(pace) = self.paces.get_mut(&event.who) {
                    pace.ends();
                }
            }
            "subagent.end" => {
                self.paces.remove(&event.who);
            }
            "tool.start" => self.started(event),
            "tool.end" => self.ended(event),
            "shell" => self.ran(event),
            "shell.edit" => {
                if let Some(call) = event.call()
                    && let Ok(beside) = event
                        .posted
                        .get("beside")
                        .map(|v| serde_json::from_value(v.clone()))
                        .transpose()
                {
                    self.edits.entry(event.who.clone()).or_default().insert(
                        (call.to_owned(), event.at.unix_seconds()),
                        beside.unwrap_or_default(),
                    );
                }
            }
            "request" => self.requested(event, task),
            "compaction" => self.compacted(event, task),
            _ => {}
        }
    }

    /// A comparison can finish before or after the request is told.
    fn edited(&self, turn: &Turn) -> bool {
        let Some(edits) = self.edits.get(&turn.who) else {
            return turn.did.edits;
        };
        let calls = &turn.did.calls;
        turn.did.edits
            || calls
                .iter()
                .filter_map(|id| edits.get(id))
                .any(|beside| beside.iter().all(|other| calls.contains(other)))
    }

    /// The turns its agents made for the task whose key is `task`, in the order they were told.
    fn made_for(&self, task: &str) -> &[Turn] {
        self.turns.get(task).map_or(&[], Vec::as_slice)
    }

    /// The turn kept at `place`.
    fn turn(&mut self, (task, place): &Kept) -> Option<&mut Turn> {
        self.turns.get_mut(task)?.get_mut(*place)
    }

    /// Adds what a tool did to the turn whose request asked for it, where one is `given`.
    fn add(&mut self, given: Option<(Kept, Did)>) {
        if let Some((place, did)) = given
            && let Some(turn) = self.turn(&place)
        {
            turn.did.add(did);
        }
    }

    fn started(&mut self, event: &Event) {
        let tool = event.posted["tool"].as_str().unwrap_or_default();
        let pace = self.paces.entry(event.who.clone()).or_default();
        let given = pace.starts((tool, event.call()), event.at, Did::started(event));
        self.add(given);
    }

    fn ran(&mut self, event: &Event) {
        let pace = self.paces.entry(event.who.clone()).or_default();
        let given = pace.runs(Did::ran(event));
        self.add(given);
    }

    fn ended(&mut self, event: &Event) {
        let pace = self.paces.get_mut(&event.who);
        let last = pace.and_then(|pace| pace.ended(event.call(), event.at));
        if let Some(turn) = last.and_then(|last| self.turn(&last)) {
            turn.until = turn.until.max(event.at);
        }
    }

    fn requested(&mut self, event: &Event, task: Option<&str>) {
        let tools = strings(&event.posted["tools"]);
        let unlisted = event.posted.get("tools").is_none();
        let own = task.map(|task| (task.to_owned(), self.made_for(task).len()));
        let pace = self.paces.entry(event.who.clone()).or_default();
        let (span, did) = pace.requested((event.at, own), &tools, unlisted, event.is_group());
        let Some(task) = task else { return };
        self.turns.entry(task.to_owned()).or_default().push(Turn {
            who: event.who.clone(),
            span,
            until: event.at,
            tokens: event.tokens().unwrap_or_else(Counts::unreported),
            requests: event.requests(),
            tools,
            did,
        });
    }

    /// Keeps a compaction's own request, which counts as the main agent's, where it reports its
    /// tokens.
    fn compacted(&mut self, event: &Event, task: Option<&str>) {
        let (Some(task), Some(tokens)) = (task, event.tokens()) else {
            return;
        };
        self.turns.entry(task.to_owned()).or_default().push(Turn {
            who: Who::Main,
            span: Span {
                from: event.at,
                tools_from: event.at,
                waited: 0,
            },
            until: event.at,
            tokens,
            requests: Some(0),
            tools: Vec::new(),
            did: Did::default(),
        });
    }
}

#[cfg(test)]
mod tests;
