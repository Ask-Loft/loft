//! Attribute working tree changes to shell calls between their recorded start and end.
//! Only the page server's live loop asks git. Replay takes the resulting events alone.
use std::collections::HashMap;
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
    /// Last second in which another call may have written.
    through: Option<Time>,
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
            self.through = Some(self.through.map_or(event.at, |last| last.max(event.at)));
            if task
                && call.branch == branch
                && call.start <= event.at
                && (call.compare || call.explicit)
            {
                call.end = event.at;
                self.queued.push(call);
            }
            return;
        }
        let class = event.posted["shellWork"].as_str();
        let edits = event.posted["edits"]
            .as_array()
            .is_some_and(|edits| !edits.is_empty());
        if event.kind != "tool.start" || (class.is_none() && !edits) {
            return;
        }
        // Even a check can change files. Disallow ambiguous seconds in both directions,
        // including calls delivered together or while a comparison is under way.
        for other in &mut self.open {
            other.compare = false;
        }
        let running = self.running.iter_mut().flat_map(|run| &mut run.calls);
        for other in self.queued.iter_mut().chain(running) {
            if other.end >= event.at {
                other.compare = false;
            }
        }
        let alone = self.open.is_empty() && self.through.is_none_or(|last| last < event.at);
        self.open.push(Call {
            agent,
            id: id.to_owned(),
            branch: branch.to_owned(),
            start: event.at,
            end: event.at,
            compare: task && alone && matches!(class, Some("compare" | "write")),
            explicit: task && matches!(class, Some("write" | "explicit")),
        });
    }

    fn answered(&mut self, now: Duration, timeout: bool) {
        if timeout && self.overrun {
            self.resume = now + Duration::from_secs(600);
            self.overrun = false;
        } else {
            self.overrun = timeout;
        }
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
    fn record_edit(&self, home: &Home, tree: String, call: Call) -> Option<LogAt> {
        let mut line = agent_event(&call.agent, &tree, "shell.edit", call.start);
        line["call"] = json!(call.id);
        line["tree"] = json!(tree);
        line["branch"] = json!(call.branch);
        let event = Event::read(&line).ok()?;
        let mut kept = self.lock();
        append(home, &event, &line).ok()?;
        if let Some(session) = kept.get_mut(&event.session_key()) {
            session.steps.take(&event, None);
        }
        Some((tree, call.branch))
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
            self.shells()
                .entry(arrival.store.tree().to_owned())
                .or_default()
                .hear(
                    event,
                    arrival.store.branch(),
                    arrival.toward().task().is_some(),
                );
        }
    }

    pub(in crate::yard::serve) fn shell_edits(&self, home: &Home, now: Duration) -> Vec<LogAt> {
        let mut done = Vec::new();
        for (tree, state) in &mut *self.shells() {
            for call in state.poll(tree, now) {
                done.push((tree.display().to_string(), call));
            }
        }
        done.into_iter()
            .filter_map(|(tree, call)| self.record_edit(home, tree, call))
            .collect()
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
}
