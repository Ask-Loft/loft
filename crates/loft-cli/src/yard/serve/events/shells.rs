//! Attribute working tree changes to shell calls between their recorded start and end.
//! Only the page server's live loop asks git. Replay takes the resulting events alone.
use std::collections::{HashMap, VecDeque};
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

struct Call {
    agent: Agent,
    id: String,
    branch: String,
    start: Time,
    end: Time,
    compare: bool,
    explicit: bool,
}

impl Call {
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
    recent: VecDeque<(Time, Time)>,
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
        let agent = event.agent();
        if matches!(event.kind.as_str(), "turn.end" | "subagent.end") {
            self.open.retain(|call| call.agent != agent);
            return;
        }
        let Some(id) = event.call().filter(|id| !id.is_empty()) else {
            return;
        };
        if event.kind == "tool.end" {
            let Some(index) = self
                .open
                .iter()
                .position(|c| c.agent == agent && c.id == id)
            else {
                return;
            };
            let mut call = self.open.swap_remove(index);
            if call.start > event.at {
                return;
            }
            call.end = event.at;
            self.closed(call, branch, task);
            return;
        }
        let class = event.posted["shellWork"].as_str();
        let edits = event.posted["edits"]
            .as_array()
            .is_some_and(|edits| !edits.is_empty());
        if event.kind != "tool.start" || (class.is_none() && !edits) {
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
            agent,
            id: id.to_owned(),
            branch: branch.to_owned(),
            start: event.at,
            end: event.at,
            compare: task && matches!(class, Some("compare" | "write")),
            explicit: task && matches!(class, Some("write" | "explicit")),
        });
    }

    fn pending(&mut self) -> impl Iterator<Item = &mut Call> {
        self.queued
            .iter_mut()
            .chain(self.running.iter_mut().flat_map(|run| &mut run.calls))
    }

    fn closed(&mut self, mut call: Call, branch: &str, task: bool) {
        let overlaps = |(start, end)| call.start <= end && start <= call.end;
        if self.recent.iter().copied().any(overlaps) {
            call.compare = false;
        }
        for other in self.pending() {
            if overlaps((other.start, other.end)) {
                other.compare = false;
                call.compare = false;
            }
        }
        if self.recent.len() >= 64 {
            self.recent.pop_front();
        }
        self.recent.push_back((call.start, call.end));
        if task && call.branch == branch && (call.compare || call.explicit) {
            self.queued.push(call);
        }
    }

    fn answered(&mut self, now: Duration, timeout: bool) {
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
        // Until another writer ends its interval may cover any second from its start.
        if let Some(first) = self.open.iter().map(|call| call.start).min() {
            for call in self.pending() {
                call.compare &= call.end < first;
            }
        }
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
            self.answered(
                now,
                answer
                    .as_ref()
                    .is_err_and(|e| e.kind() == io::ErrorKind::TimedOut),
            );
            let times = answer.ok();
            edits.extend(run.calls.into_iter().filter(|c| c.edited(times.as_deref())));
        }
        let calls = std::mem::take(&mut self.queued);
        if now >= self.resume
            && let Some(first) = calls.iter().find(|c| c.compare)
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
        edits.extend(calls.into_iter().filter(|c| c.explicit));
        edits
    }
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

    pub(super) fn observe(&self, event: &Event, arrival: &Arrival, repeated: bool) {
        if !repeated
            && matches!(
                event.kind.as_str(),
                "tool.start" | "tool.end" | "turn.end" | "subagent.end"
            )
        {
            let dir = Path::new(&event.dir);
            let log = arrival.store.tree();
            let tree = if dir == log {
                log.to_owned()
            } else {
                let real = real(dir);
                containing(&real).unwrap_or(&real).to_owned()
            };
            let task = tree == log && arrival.toward().task().is_some();
            self.shells()
                .entry(tree)
                .or_default()
                .hear(event, arrival.store.branch(), task);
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
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn tool(session: &str, second: u32, work: Option<&str>) -> Event {
        let kind = if work.is_some() {
            "tool.start"
        } else {
            "tool.end"
        };
        Event::read(
            &json!({"kind":kind,"call":"same","session":session,"dir":std::env::temp_dir(),
            "at":format!("2026-01-01T10:00:{second:02}Z"), "shellWork":work}),
        )
        .unwrap()
    }

    fn ended(tree: &mut Tree, work: &str) {
        tree.hear(&tool("one", 2, Some(work)), "main", true);
        tree.hear(&tool("one", 4, None), "main", true);
    }

    #[test]
    fn only_a_write_in_the_calls_inclusive_seconds_counts_when_git_answers() {
        let mut tree = Tree::default();
        ended(&mut tree, "write");
        let call = &tree.queued[0];
        let first = call.start.unix_seconds();
        assert!(call.edited(Some(&[first])));
        assert!(call.edited(Some(&[first + 2])));
        assert!(!call.edited(Some(&[first - 1, first + 3])));
        assert!(!call.edited(Some(&[])));
        assert!(call.edited(None));
        let mut script = Tree::default();
        ended(&mut script, "compare");
        assert!(!script.queued[0].edited(None));
    }

    #[test]
    fn overlapping_agents_leave_only_their_explicit_writes() {
        let mut tree = Tree::default();
        tree.hear(&tool("one", 1, Some("compare")), "main", true);
        tree.hear(&tool("two", 2, Some("write")), "main", true);
        tree.hear(&tool("one", 3, None), "main", true);
        tree.hear(&tool("two", 4, None), "main", true);
        let edits = tree.poll(Path::new("unused"), Duration::ZERO);
        assert!(tree.running.is_none());
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].agent.session, "two");
        let mut git = Tree::default();
        ended(&mut git, "explicit");
        assert_eq!(git.poll(Path::new("unused"), Duration::ZERO).len(), 1);
        assert!(git.running.is_none());
    }

    #[test]
    fn comparison_needs_both_ends_of_a_call_in_a_task() {
        let mut tree = Tree::default();
        tree.hear(&tool("one", 1, Some("write")), "main", false);
        tree.hear(&tool("one", 2, None), "main", false);
        tree.hear(&tool("one", 3, Some("write")), "main", true);
        tree.hear(&tool("two", 4, None), "main", true);
        assert!(tree.queued.is_empty());
    }

    #[test]
    fn a_running_status_holds_the_next_comparison_for_the_same_tree() {
        let mut tree = Tree::default();
        let (send, recv) = mpsc::channel();
        tree.running = Some(Run {
            calls: Vec::new(),
            worker: thread::spawn(move || recv.recv().unwrap()),
        });
        ended(&mut tree, "compare");
        assert!(tree.poll(Path::new("unused"), Duration::ZERO).is_empty());
        assert_eq!(tree.queued.len(), 1);
        send.send(Ok(vec![])).unwrap();
        tree.running.take().unwrap().worker.join().unwrap().unwrap();
    }

    #[test]
    fn only_two_consecutive_timeouts_suspend_comparisons_for_ten_minutes() {
        let mut tree = Tree::default();
        let now = Duration::from_secs(30);
        for overrun in [true, false, true] {
            tree.answered(now, overrun);
            assert_eq!(tree.resume, Duration::ZERO);
        }
        tree.answered(now, true);
        assert_eq!(tree.resume, Duration::from_secs(630));
        ended(&mut tree, "write");
        assert_eq!(
            tree.poll(Path::new("unused"), Duration::from_secs(629))
                .len(),
            1
        );
        assert!(tree.running.is_none());
    }

    #[test]
    fn an_abandoned_call_does_not_block_another_sessions_work_the_next_day() {
        let mut tree = Tree::default();
        let mut orphan = tool("lost", 1, Some("compare"));
        orphan.at = "2025-12-31T10:00:01Z".parse().unwrap();
        tree.hear(&orphan, "main", true);
        ended(&mut tree, "compare");
        assert_eq!(tree.queued.len(), 1);
        assert!(tree.queued[0].compare);
    }

    #[test]
    fn separate_intervals_stay_separate_when_the_later_batch_arrives_first() {
        let mut tree = Tree::default();
        tree.hear(&tool("two", 20, Some("compare")), "main", true);
        tree.hear(&tool("two", 21, None), "main", true);
        ended(&mut tree, "compare");
        assert_eq!(tree.queued.iter().filter(|call| call.compare).count(), 2);
    }

    #[test]
    fn an_edit_is_retried_after_a_transient_log_failure_without_repeating_git() {
        let root = std::env::temp_dir().join(format!("loft-edit-{}", uuid::Uuid::new_v4()));
        let home = Home::at(&root);
        let sessions = Sessions::default();
        let mut tree = Tree::default();
        ended(&mut tree, "explicit");
        sessions.shells().insert(root.clone(), tree);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("events"), "busy").unwrap();
        assert_eq!(
            sessions.shell_edits(&home, Duration::ZERO),
            Vec::<LogAt>::new()
        );
        std::fs::remove_file(root.join("events")).unwrap();
        let areas = sessions.shell_edits(&home, Duration::from_secs(1));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(areas.len(), 1);
    }

    #[test]
    fn a_fallback_log_never_supplies_a_different_worktree_for_comparison() {
        use yardlog::session::placed::Placed;
        use yardlog_store::{Place, YardStore};
        let tree = std::env::temp_dir().join("other");
        let store = YardStore::new(Place {
            tree: tree.clone(),
            branch: Some("main".into()),
            common_dir: tree.join(".git"),
            git_yard: tree.join(".git/yard"),
        })
        .unwrap();
        let arrival = Arrival {
            store,
            stage: None,
            open: vec![],
            placed: Placed::read(&json!({"cycle":"c","task":"t"})),
        };
        let sessions = Sessions::default();
        sessions.observe(&tool("one", 1, Some("compare")), &arrival, false);
        sessions.observe(&tool("one", 2, None), &arrival, false);
        assert!(
            sessions
                .shells()
                .values()
                .all(|tree| tree.queued.is_empty())
        );
    }
}
