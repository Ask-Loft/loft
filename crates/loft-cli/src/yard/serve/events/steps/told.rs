//! The steps of a task as the page reads them: each agent's turns joined while they go on with
//! the same work, in the order the steps began, and the sums of each kind of work. A turn that
//! edits a file begins a step of changes and one that runs a check a step of checks; every other
//! turn belongs to the step its agent is in, the first of which is study.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use yardlog::session::usage::Counts;
use yardlog::{Agent, Time};

use super::{Steps, Turn};
use crate::yard::session::event::{Who, agent_of};

/// How many seconds before its request is told a tool may start: the clock's own second, and the
/// time a host takes to tell of the request.
const AHEAD: u64 = 2;

/// What a step was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Work {
    Study,
    Change,
    Check,
}

impl Work {
    const ALL: [Self; 3] = [Self::Study, Self::Change, Self::Check];

    const fn as_str(self) -> &'static str {
        match self {
            Self::Study => "study",
            Self::Change => "change",
            Self::Check => "check",
        }
    }
}

/// A run of a check an Assembly declares: the host, the session and the subagent, where one,
/// that started it, and when.
#[derive(Debug)]
struct Run {
    host: String,
    session: String,
    subagent: Option<String>,
    at: Time,
}

/// The Assembly whose tasks' steps are asked for: its sessions, its tasks with counted tokens,
/// and the runs of the checks it declares. A hook records such a run in Yard Log and tells the
/// page server nothing of its command.
#[derive(Debug, Default)]
pub struct Asked {
    sessions: Vec<(String, String)>,
    tasks: BTreeSet<String>,
    runs: Vec<Run>,
}

/// The items of the list `value` holds under `name`.
fn items<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    value[name].as_array().into_iter().flatten()
}

impl Asked {
    /// What `log`, a Yard Log with its token sums as the page reads it, asks for.
    pub fn of(log: &Value) -> Self {
        let sums = &log["tokenSums"];
        let sessions = items(sums, "sessions").filter_map(|session| {
            let host = session["host"].as_str()?;
            Some((host.to_owned(), session["session"].as_str()?.to_owned()))
        });
        let tasks = items(sums, "tasks").filter_map(|task| task["task"].as_str());
        let runs = items(log, "stages").flat_map(|stage| items(stage, "runs"));
        Self {
            sessions: sessions.collect(),
            tasks: tasks.map(str::to_owned).collect(),
            runs: runs.filter_map(Run::read).collect(),
        }
    }

    /// Each session of the Assembly, by its host and its native identifier.
    pub fn sessions(&self) -> &[(String, String)] {
        &self.sessions
    }

    /// The steps the agents of the session `session` of `host` took for each task asked for, by
    /// the task's key, each agent's in the order they began.
    fn taken<'a>(
        &'a self,
        steps: &'a Steps,
        (host, session): (&'a str, &'a str),
    ) -> impl Iterator<Item = (&'a str, Vec<Step>)> {
        let taken = self.tasks.iter().map(move |task| {
            let mut current: BTreeMap<&Who, Step> = BTreeMap::new();
            let mut taken = Vec::new();
            for turn in steps.made_for(task) {
                let agent = agent_of(host, session, &turn.who);
                let work = self.work_of(turn, &agent, steps.edited(turn));
                taken.extend(Self::join(&mut current, agent, turn, work));
            }
            taken.extend(current.into_values());
            (task.as_str(), taken)
        });
        taken.filter(|(_, taken)| !taken.is_empty())
    }

    /// The work `turn` of `agent` begins or goes on with; none where it neither edits a file nor
    /// runs a check, and so goes on with whatever its agent is at.
    fn work_of(&self, turn: &Turn, agent: &Agent, edited: bool) -> Option<Work> {
        if edited {
            return Some(Work::Change);
        }
        let checks = turn.did.checks || self.runs.iter().any(|run| run.was_in(turn, agent));
        checks.then_some(Work::Check)
    }

    /// Joins `turn` of `agent` to the step the agent is in, as `current` holds it, or begins its
    /// next step with it, giving the step the agent leaves.
    fn join<'a>(
        current: &mut BTreeMap<&'a Who, Step>,
        agent: Agent,
        turn: &'a Turn,
        work: Option<Work>,
    ) -> Option<Step> {
        if let Some(step) = current.get_mut(&turn.who)
            && work.is_none_or(|work| step.work == work)
        {
            step.add(turn);
            return None;
        }
        let mut next = Step::begun(work.unwrap_or(Work::Study), agent, turn);
        next.add(turn);
        current.insert(&turn.who, next)
    }
}

impl Run {
    fn read(run: &Value) -> Option<Self> {
        let started = &run["started"];
        let by = &started["by"];
        Some(Self {
            host: by["host"].as_str()?.to_owned(),
            session: by["session"].as_str()?.to_owned(),
            subagent: by["agent"].as_str().map(str::to_owned),
            at: started["at"].as_str()?.parse().ok()?,
        })
    }

    /// Whether it started while `turn` of `agent` ran its tools.
    fn was_in(&self, turn: &Turn, agent: &Agent) -> bool {
        let subagent = agent.subagent.as_ref().map(|sub| &sub.id);
        self.host == agent.host
            && self.session == agent.session
            && self.subagent.as_ref() == subagent
            && self.at.unix_seconds() + AHEAD >= turn.span.tools_from.unix_seconds()
            && self.at <= turn.until
    }
}

/// What turns took together.
#[derive(Debug, Clone, Copy, Default)]
struct Took {
    tokens: Option<Counts>,
    seconds: u64,
    /// The model requests whose number is known.
    requests: u64,
    /// Whether there were others.
    more: bool,
}

impl Took {
    fn of(turn: &Turn) -> Self {
        let (from, until) = (turn.span.from.unix_seconds(), turn.until.unix_seconds());
        Self {
            tokens: Some(turn.tokens),
            seconds: until.saturating_sub(from).saturating_sub(turn.span.waited),
            requests: turn.requests.unwrap_or(0),
            more: turn.requests.is_none(),
        }
    }

    fn add(&mut self, other: Self) {
        if let Some(tokens) = other.tokens {
            self.tokens.get_or_insert_default().add(tokens);
        }
        self.seconds = self.seconds.saturating_add(other.seconds);
        self.requests = self.requests.saturating_add(other.requests);
        self.more |= other.more;
    }

    fn sum(all: impl IntoIterator<Item = Self>) -> Self {
        let mut sum = Self::default();
        all.into_iter().for_each(|took| sum.add(took));
        sum
    }

    /// Writes what they took into `fields`: the four counts, their sum, the seconds at work and
    /// the number of model requests, marked partial where a group's host did not say its own.
    fn fill(self, fields: &mut Value) {
        let tokens = self.tokens.unwrap_or_default();
        fields["tokens"] = tokens.json();
        fields["total"] = json!(tokens.total());
        fields["seconds"] = json!(self.seconds);
        fields["requests"] = json!(self.requests);
        if self.more {
            fields["requestsPartial"] = json!(true);
        }
    }
}

/// One step of an agent: turns that went on with the same work.
#[derive(Debug)]
struct Step {
    work: Work,
    agent: Agent,
    started: Time,
    ended: Time,
    took: Took,
    tools: BTreeMap<String, u64>,
    programs: BTreeSet<String>,
}

impl Step {
    fn begun(work: Work, agent: Agent, turn: &Turn) -> Self {
        Self {
            work,
            agent,
            started: turn.span.from,
            ended: turn.until,
            took: Took::default(),
            tools: BTreeMap::new(),
            programs: BTreeSet::new(),
        }
    }

    fn add(&mut self, turn: &Turn) {
        self.ended = self.ended.max(turn.until);
        self.took.add(Took::of(turn));
        for tool in &turn.tools {
            *self.tools.entry(tool.clone()).or_default() += 1;
        }
        self.programs.extend(turn.did.programs.iter().cloned());
    }

    fn json(&self) -> Value {
        let called = self.tools.iter();
        let called = called.map(|(tool, calls)| json!({ "tool": tool, "calls": calls }));
        let mut fields = json!({
            "kind": self.work.as_str(),
            "host": self.agent.host,
            "session": self.agent.session,
            "started": self.started.to_string(),
            "ended": self.ended.to_string(),
            "tools": called.collect::<Vec<_>>(),
            "programs": self.programs,
        });
        if let Some(sub) = &self.agent.subagent {
            fields["agent"] = json!({ "id": sub.id, "type": sub.kind });
        }
        self.took.fill(&mut fields);
        fields
    }
}

/// The steps of an Assembly's tasks, gathered from each of its sessions.
#[derive(Debug, Default)]
pub struct Told(BTreeMap<String, Vec<Step>>);

impl Told {
    /// Adds the steps the agents of the session `session` of `host` took for the tasks `asked`
    /// names, each agent's apart.
    pub fn add(&mut self, steps: &Steps, (host, session): (&str, &str), asked: &Asked) {
        for (task, taken) in asked.taken(steps, (host, session)) {
            self.0.entry(task.to_owned()).or_default().extend(taken);
        }
    }

    /// Each task by its key, with the sums of all its steps and of each kind of work, and its
    /// steps in the order they began.
    pub fn json(self) -> Value {
        let tasks = self.0.into_iter().map(|(task, mut steps)| {
            steps.sort_by_key(|step| step.started);
            let mut fields = json!({
                "task": task,
                "work": sums(&steps),
                "steps": steps.iter().map(Step::json).collect::<Vec<_>>(),
            });
            Took::sum(steps.iter().map(|step| step.took)).fill(&mut fields);
            fields
        });
        Value::Array(tasks.collect())
    }
}

/// The sums of each kind of work `steps` hold, in the order study, changes, checks.
fn sums(steps: &[Step]) -> Value {
    let summed = Work::ALL.into_iter().filter_map(|work| {
        let of_it = steps.iter().filter(|step| step.work == work);
        let took = Took::sum(of_it.map(|step| step.took));
        took.tokens?;
        let mut fields = json!({ "kind": work.as_str() });
        took.fill(&mut fields);
        Some(fields)
    });
    Value::Array(summed.collect())
}
