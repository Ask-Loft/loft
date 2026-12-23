//! Where an agent is between its events, by which each tool call is matched with the request that asked for
//! it. A host tells of a tool call's start and of a shell command's programs just before or just after that
//! request, so each is matched with the tools a request names. Nothing names those of a request that is
//! told with no list of them, so the turn's first event is taken for the order its host keeps to: where
//! that is a request, a tool is given to the last one before it, and where it is a tool, to the next one. A
//! host that keeps to no order may have a tool given to the neighbor of the request that asked for it.

use std::collections::BTreeSet;

use yardlog::Time;

use super::Did;

/// The tools that hold a request until the person answers.
const WAITING: &[&str] = &["AskUserQuestion", "ExitPlanMode", "request_user_input"];

/// Whether the tool named `tool` waits for the person.
fn waits(tool: &str) -> bool {
    WAITING.contains(&tool) || tool.ends_with("yard_wait")
}

/// Where a turn is kept: its task and its place among that task's.
pub type Kept = (String, usize);

/// What an agent's next events are matched with.
#[derive(Debug, Default)]
pub struct Pace {
    /// Its last request, where it was made for a task.
    last: Option<Kept>,
    /// The tools its last request named whose start has not come.
    asked: Vec<String>,
    /// The shell commands its last request asked for whose programs have not come.
    shells: usize,
    /// What was told of before the request that asked for it.
    early: Unasked,
    /// The same of the turn before, which only a request that names it is given.
    past: Unasked,
    order: Order,
    /// The calls under way that wait for the person, by their ids.
    waiting: BTreeSet<String>,
    /// Since when the agent works on what comes next.
    free: Option<Time>,
}

/// The tools told of that no request was given yet.
#[derive(Debug, Default)]
struct Unasked {
    /// The calls that started, by their tools.
    calls: Vec<(String, Did)>,
    /// The programs of the shell commands.
    shells: Vec<Did>,
}

/// Which of a request and the tools it asked for the turn under way told of first.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Order {
    #[default]
    Unseen,
    ToolsFirst,
    /// The last request, and whether it was told with no list of its tools.
    RequestFirst {
        unlisted: bool,
    },
}

impl Pace {
    /// Begins a turn at `at`: what no request was given yet is not the turn's own.
    pub fn begins(&mut self, at: Time) {
        self.free = Some(at);
        self.order = Order::Unseen;
        self.past = std::mem::take(&mut self.early);
    }

    /// Takes in that the turn ended.
    pub const fn ends(&mut self) {
        self.free = None;
    }

    /// Takes in the start of the tool `tool` by its id `call`, which `did` something, and gives the
    /// request it is added to, where one was told of that asked for it.
    pub fn starts(&mut self, tool: &str, call: Option<&str>, did: Did) -> Option<(Kept, Did)> {
        if let Some(call) = call.filter(|_| waits(tool)) {
            self.waiting.insert(call.to_owned());
        }
        if self.take_unlisted() || self.take_asked(tool) {
            return Some((self.last.clone()?, did));
        }
        self.early.calls.push((tool.to_owned(), did));
        None
    }

    /// The same of a shell command, which `did` something.
    pub fn runs(&mut self, did: Did) -> Option<(Kept, Did)> {
        if self.take_unlisted() || self.shells > 0 {
            self.shells = self.shells.saturating_sub(1);
            return Some((self.last.clone()?, did));
        }
        self.early.shells.push(did);
        None
    }

    /// Takes in that the call `call` ended at `at`, and gives the request it kept at work: none where it
    /// waited for the person.
    pub fn ended(&mut self, call: Option<&str>, at: Time) -> Option<Kept> {
        self.free = Some(at);
        let waited = call.is_some_and(|call| self.waiting.remove(call));
        self.last.clone().filter(|_| !waited)
    }

    /// Takes in a request that ended at `at`, is kept at `place` where it was made for a task, and asked
    /// for `tools`, or was told with no list of them. Gives since when the agent worked on it, and what
    /// the tools did that were told of before it.
    pub fn requested(
        &mut self,
        (at, place): (Time, Option<Kept>),
        tools: &[String],
        unlisted: bool,
    ) -> (Time, Did) {
        let from = self.free.unwrap_or(at).min(at);
        self.free = Some(at);
        self.last = place;
        (from, self.asks(tools, unlisted))
    }

    /// Takes in a request that asked for `tools`, or that was told with no list of them, and gives what
    /// of them was told of before it.
    fn asks(&mut self, tools: &[String], unlisted: bool) -> Did {
        if self.order != Order::ToolsFirst {
            self.order = Order::RequestFirst { unlisted };
        }
        let early = std::mem::take(&mut self.early);
        let past = std::mem::take(&mut self.past);
        let mut did = Did::default();
        self.asked = tools.to_vec();
        for (tool, early) in early.calls {
            self.take_asked(&tool);
            did.add(early);
        }
        for (tool, past) in past.calls {
            if self.take_asked(&tool) {
                did.add(past);
            }
        }
        let shells = tools.iter().filter(|tool| is_shell(tool)).count();
        let mut told = early.shells;
        let more = shells.saturating_sub(told.len());
        told.extend(past.shells.into_iter().take(more));
        self.shells = shells.saturating_sub(told.len());
        for early in told {
            did.add(early);
        }
        did
    }

    /// Takes in the start of `tool`, and gives whether the last request asked for it by name.
    fn take_asked(&mut self, tool: &str) -> bool {
        let place = self.asked.iter().position(|asked| asked == tool);
        place.map(|place| self.asked.swap_remove(place)).is_some()
    }

    /// Takes in that a tool was told of, and gives whether it is the last request's, which was told
    /// with no list of its tools.
    fn take_unlisted(&mut self) -> bool {
        if self.order == Order::Unseen {
            self.order = Order::ToolsFirst;
        }
        self.order == Order::RequestFirst { unlisted: true }
    }
}

/// The name of the tool a shell command is called through.
fn is_shell(tool: &str) -> bool {
    matches!(tool, "Bash" | "shell" | "exec_command" | "local_shell")
}
