//! Attribute working tree changes to shell calls between their recorded start and end.
//! Only the page server's live loop asks git. Replay takes the resulting events alone.
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::json;
use yardlog::{Agent, Time};
use yardlog_store::git::YardGit;
use yardlog_store::home::Home;

use super::{Arrival, Event, LogAt, Sessions, append};
use crate::yard::session::event::agent_event;
use crate::yard::working_tree::{containing, real};

pub(super) type Shells = HashMap<PathBuf, Tree>;

#[derive(Clone)]
struct Call {
    agent: Agent,
    id: String,
    branch: String,
    turn: Option<String>,
    start: Time,
    end: Time,
    compare: bool,
    explicit: bool,
    beside: BTreeSet<(String, u64)>,
}

impl Call {
    fn bounded_by(&self, event: &Event) -> bool {
        let turn = event.posted["turn"].as_str();
        let same = turn.is_some() && turn == self.turn.as_deref();
        if event.kind == "turn.start" {
            self.start < event.at && !same
        } else {
            self.start <= event.at && (turn.is_none() || self.turn.is_none() || same)
        }
    }

    // The host can report the request after its tools. Leave same-agent overlaps
    // to Steps, where both calls have been assigned to requests.
    fn beside(&mut self, other: &Self) {
        if self.agent != other.agent || self.beside.len() >= 64 {
            self.compare = false;
        } else if self.compare {
            self.beside
                .insert((other.id.clone(), other.start.unix_seconds()));
        }
    }

    fn decide(mut self, open: &[Self], times: Option<&[u64]>) -> Option<Self> {
        let end = self.end;
        for other in open.iter().filter(|other| other.start <= end) {
            self.beside(other);
        }
        if !self.compare || times.is_none() {
            self.beside.clear();
        }
        self.edited(times).then_some(self)
    }

    fn edited(&self, times: Option<&[u64]>) -> bool {
        let Some(times) = times.filter(|_| self.compare) else {
            return self.explicit;
        };
        let window = self.start.unix_seconds()..=self.end.unix_seconds();
        // The worker sorted these once for all calls in its batch.
        let first = times.partition_point(|at| at < window.start());
        times.get(first).is_some_and(|at| window.contains(at))
    }
}

#[derive(Default)]
pub(super) struct Tree {
    open: Vec<Call>,
    /// Recent intervals, including checks, for batches that arrive out of order.
    recent: VecDeque<Call>,
    forgotten_through: Option<Time>,
    retry: Vec<Call>,
    queued: Vec<Call>,
    running: Option<Run>,
    overrun: bool,
    resume: Duration,
}

struct Run {
    calls: Vec<Call>,
    worker: JoinHandle<io::Result<Vec<u64>>>,
}

impl Tree {
    fn hear(&mut self, event: &Event, branch: &str, task: bool) {
        if event.kind == "tool.start" {
            self.start(event, branch, task, true);
            return;
        }
        let agent = event.agent();
        if matches!(
            event.kind.as_str(),
            "turn.start" | "turn.end" | "subagent.end"
        ) {
            // The turn bounds an unfinished call. Its time can rule out
            // another writer but cannot establish an edit of its own.
            while let Some(index) = self
                .open
                .iter()
                .position(|call| call.agent == agent && call.bounded_by(event))
            {
                let mut call = self.open.swap_remove(index);
                call.end = event.at.max(call.start);
                self.closed(call, branch, false);
            }
            return;
        }
        let Some(id) = event.call().filter(|id| !id.is_empty()) else {
            return;
        };
        if event.kind == "tool.end" {
            let Some(index) = self
                .open
                .iter()
                .position(|c| c.agent == agent && c.id == id && c.start <= event.at)
            else {
                return;
            };
            let mut call = self.open.swap_remove(index);
            if event.posted["denied"] == true {
                return;
            }
            call.end = event.at;
            self.closed(call, branch, task);
        }
    }

    fn start(&mut self, event: &Event, branch: &str, task: bool, local: bool) {
        let Some(id) = event.call().filter(|id| !id.is_empty()) else {
            return;
        };
        let class = event.posted["shellWork"].as_str();
        let edits = event.posted["edits"]
            .as_array()
            .is_some_and(|edits| !edits.is_empty());
        if class.is_none() && !edits {
            return;
        }
        // A crashed host may never end either its call or its turn. Limit how
        // long such a start can rule out evidence, and bound abandoned state.
        self.open.retain(|call| {
            event
                .at
                .unix_seconds()
                .saturating_sub(call.start.unix_seconds())
                < 3600
        });
        if self.open.len() >= 64 {
            self.open.remove(0);
        }
        self.open.push(Call {
            agent: event.agent(),
            id: id.to_owned(),
            branch: branch.to_owned(),
            turn: event.posted["turn"].as_str().map(str::to_owned),
            start: event.at,
            end: event.at,
            compare: task && matches!(class, Some("compare" | "write")),
            beside: BTreeSet::new(),
            explicit: task && local && matches!(class, Some("write" | "explicit")),
        });
    }

    fn pending(&mut self) -> impl Iterator<Item = &mut Call> {
        self.queued
            .iter_mut()
            .chain(self.running.iter_mut().flat_map(|run| &mut run.calls))
    }

    fn closed(&mut self, mut call: Call, branch: &str, task: bool) {
        if self
            .forgotten_through
            .is_some_and(|last| call.start <= last)
        {
            call.compare = false;
        }
        for other in self.pending() {
            if call.start <= other.end && other.start <= call.end {
                other.beside(&call);
            }
        }
        for other in &self.recent {
            if call.start <= other.end && other.start <= call.end {
                call.beside(other);
            }
        }
        if self.recent.len() >= 64
            && let Some(old) = self.recent.pop_front()
        {
            self.forgotten_through = Some(
                self.forgotten_through
                    .map_or(old.end, |last| last.max(old.end)),
            );
        }
        self.recent.push_back(call.clone());
        if task && call.branch == branch && (call.compare || call.explicit) {
            self.queued.push(call);
        }
    }

    fn answered(&mut self, now: Duration, answer: &io::Result<Vec<u64>>) {
        let timeout = answer
            .as_ref()
            .is_err_and(|e| e.kind() == io::ErrorKind::TimedOut);
        if timeout && self.overrun {
            self.resume = now + Duration::from_secs(600);
            self.overrun = false;
        } else {
            self.overrun = timeout;
        }
    }

    fn ready(&mut self, tree: &Path, now: Duration) -> impl Iterator<Item = (Call, bool)> {
        let retries = std::mem::take(&mut self.retry)
            .into_iter()
            .map(|call| (call, false));
        retries.chain(self.poll(tree, now).into_iter().map(|call| (call, true)))
    }

    fn retry(&mut self, call: Call) {
        self.retry.push(call);
    }

    fn poll(&mut self, tree: &Path, now: Duration) -> Vec<Call> {
        let mut edits = Vec::new();
        if let Some(run) = self.running.take() {
            if !run.worker.is_finished() {
                self.running = Some(run);
                return edits;
            }
            let answer = run
                .worker
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("status failed")));
            self.answered(now, &answer);
            let times = answer.ok();
            edits.extend(
                run.calls
                    .into_iter()
                    .filter_map(|c| c.decide(&self.open, times.as_deref())),
            );
        }
        let calls = std::mem::take(&mut self.queued);
        if now >= self.resume
            && let Some(first) = calls.iter().find(|c| {
                c.compare
                    && !self
                        .open
                        .iter()
                        .any(|other| other.start <= c.end && other.agent != c.agent)
            })
        {
            let tree = tree.to_owned();
            let branch = first.branch.clone();
            if calls.iter().all(|c| !c.compare || c.branch == branch)
                && let Ok(worker) = thread::Builder::new().spawn(move || {
                    let mut times = YardGit::default().modified(&tree, &branch)?;
                    times.sort_unstable();
                    Ok(times)
                })
            {
                self.running = Some(Run { calls, worker });
                return edits;
            }
        }
        edits.extend(calls.into_iter().filter_map(|c| c.decide(&[], None)));
        edits
    }
}

/// Resolve each working directory once, before the session lock is taken.
/// A fallback log in a different worktree cannot supply evidence for this call.
pub(super) fn locations<'a>(
    events: &'a [Event],
    arrived: &[Option<Arrival>],
) -> HashMap<&'a str, PathBuf> {
    let mut at = HashMap::new();
    for (event, arrival) in events.iter().zip(arrived) {
        let Some(arrival) = arrival else { continue };
        if !matches!(event.kind.as_str(), "tool.start" | "tool.end") {
            continue;
        }
        at.entry(event.dir.as_str()).or_insert_with(|| {
            let dir = Path::new(&event.dir);
            let log = arrival.store.tree();
            if dir == log {
                return log.to_owned();
            }
            let dir = real(dir);
            let tree = containing(&dir).unwrap_or(&dir);
            // Windows can spell the same root with or without a verbatim prefix.
            if tree == log || tree == real(log) {
                log.to_owned()
            } else {
                tree.to_owned()
            }
        });
    }
    at
}

impl Sessions {
    fn record_edit(&self, home: &Home, tree: &Path, call: &Call) -> Option<LogAt> {
        let mut line = agent_event(
            &call.agent,
            &tree.to_string_lossy(),
            "shell.edit",
            call.start,
        );
        line["call"] = json!(call.id);
        if !call.beside.is_empty() {
            line["beside"] = json!(call.beside);
        }
        line["tree"] = json!(tree);
        line["branch"] = json!(call.branch);
        let event = Event::read(&line).ok()?;
        let mut kept = self.lock();
        append(home, &event, &line).ok()?;
        if let Some(session) = kept.get_mut(&event.session_key()) {
            session.steps.take(&event, None);
        }
        Some((tree.display().to_string(), call.branch.clone()))
    }

    fn shells(&self) -> std::sync::MutexGuard<'_, Shells> {
        self.shells
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Even after the log closes a boundary can end an existing interval.
    pub(super) fn unkept(&self, event: &Event, new: bool) {
        if !new {
            return;
        }
        if matches!(
            event.kind.as_str(),
            "tool.end" | "turn.start" | "turn.end" | "subagent.end"
        ) {
            for state in self.shells().values_mut() {
                state.hear(event, "", false);
            }
        }
    }

    pub(super) fn observe(
        &self,
        event: &Event,
        arrival: &Arrival,
        repeated: bool,
        locations: &HashMap<&str, PathBuf>,
    ) {
        if repeated {
            return;
        }
        let stage = arrival.store.tree();
        let branch = arrival.store.branch();
        let task = arrival.direct && arrival.toward().task().is_some();
        match event.kind.as_str() {
            "tool.start" => {
                let Some(tree) = locations.get(event.dir.as_str()) else {
                    return;
                };
                let mut shells = self.shells();
                let local = tree == stage;
                shells
                    .entry(tree.clone())
                    .or_default()
                    .start(event, branch, task && local, true);
                // The working stage may be in a different tree. A literal target in the
                // session's own tree cannot supply fallback credit there.
                if !local && arrival.direct {
                    shells
                        .entry(stage.to_owned())
                        .or_default()
                        .start(event, branch, task, false);
                }
            }
            "tool.end" | "turn.start" | "turn.end" | "subagent.end" => {
                // A command can change directory. Clear the start wherever it was seen.
                for (root, state) in &mut *self.shells() {
                    state.hear(event, branch, task && root == stage);
                }
            }
            _ => {}
        }
    }

    pub(in crate::yard::serve) fn shell_edits(&self, home: &Home, now: Duration) -> Vec<LogAt> {
        let mut done = Vec::new();
        for (tree, state) in &mut *self.shells() {
            done.extend(
                state
                    .ready(tree, now)
                    .map(|(call, retry)| (tree.clone(), call, retry)),
            );
        }
        // Never hold the observation lock while appending. Allow a transient
        // failure one more tick, without querying a later state of the tree.
        let mut changed = Vec::new();
        for (tree, call, retry) in done {
            if let Some(at) = self.record_edit(home, &tree, &call) {
                changed.push(at);
            } else if retry {
                self.shells().entry(tree).or_default().retry(call);
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
