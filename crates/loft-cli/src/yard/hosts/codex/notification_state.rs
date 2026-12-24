//! Durable notification metadata and cancellation generations; time comes from the clock port.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::commands::Caller;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub caller: Caller,
    pub thread: String,
    pub directory: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub log: String,
    pub submission: String,
    pub revision: u64,
    pub tree: String,
    pub branch: String,
    pub thread: String,
}

impl Resolution {
    pub fn marker(&self) -> String {
        format!("yard-decision-{}-{}", self.log, self.submission)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Pending,
    Available,
    #[default]
    Unavailable,
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    Queued,
    Uncertain,
    Accepted,
    Read,
    // An older `loft` wrote this state in British spelling; its ledgers still read.
    #[serde(alias = "cancelled")]
    Canceled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watcher {
    pub route: Route,
    pub armed: bool,
    pub generation: u64,
    pub availability: Availability,
    /// The turn the caller's last prompt started, which an interruption of that turn names: none
    /// where the prompt named none, or for a watcher an older `loft` kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub resolution: Resolution,
    pub generation: u64,
    pub progress: Progress,
    pub retry_at: u64,
}

#[derive(Clone, Debug)]
pub struct Attempt {
    pub marker: String,
    pub resolution: Resolution,
    pub route: Route,
    pub generation: u64,
    pub needs_receipt: bool,
}

/// What a native hook means for decision monitoring.
#[derive(Clone, Copy)]
pub enum Lifecycle {
    /// A session or subagent starts, armed.
    Start,
    /// A genuine user prompt, which rearms its caller.
    UserPrompt,
    /// An interruption or a subagent's end, which disarms its caller.
    Disarm,
    /// A session's end, which disarms every caller of the session.
    EndSession,
    /// Any other hook, a normal turn end among them, which leaves monitoring as it is.
    Other,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    pub callers: BTreeMap<String, Watcher>,
    pub deliveries: BTreeMap<String, Ticket>,
}

impl Ledger {
    pub fn observe(&mut self, route: Route, event: Lifecycle) {
        let thread = route.thread.clone();
        self.callers.entry(thread.clone()).or_insert(Watcher {
            route: route.clone(),
            armed: matches!(event, Lifecycle::Start | Lifecycle::UserPrompt),
            generation: 0,
            availability: Availability::Pending,
            turn: None,
        });
        match event {
            Lifecycle::Disarm => self.disarm(&thread),
            Lifecycle::EndSession => self.end_session(&route.caller.session),
            Lifecycle::UserPrompt => {
                if self
                    .callers
                    .get(&thread)
                    .is_some_and(|w| !w.armed || w.route != route)
                {
                    self.disarm(&thread);
                }
                let watcher = self.callers.get_mut(&thread).unwrap();
                watcher.route = route;
                watcher.armed = true;
                watcher.availability = Availability::Pending;
            }
            Lifecycle::Start | Lifecycle::Other => {}
        }
    }

    pub fn offer(&mut self, resolution: Resolution, own_read: Option<u64>) -> Option<String> {
        let watcher = self.callers.get(&resolution.thread)?;
        if !watcher.armed {
            return None;
        }
        let marker = resolution.marker();
        if self
            .deliveries
            .get(&marker)
            .is_some_and(|t| t.resolution.thread != resolution.thread)
        {
            return None;
        }
        if own_read.is_some_and(|revision| revision >= resolution.revision) {
            if let Some(ticket) = self.deliveries.get_mut(&marker) {
                ticket.progress = Progress::Read;
            }
            return None;
        }
        let ticket = self.deliveries.entry(marker.clone()).or_insert(Ticket {
            resolution,
            generation: watcher.generation,
            progress: Progress::Queued,
            retry_at: 0,
        });
        if ticket.progress == Progress::Canceled && ticket.generation != watcher.generation {
            ticket.generation = watcher.generation;
            ticket.progress = Progress::Queued;
            ticket.retry_at = 0;
        }
        matches!(ticket.progress, Progress::Queued | Progress::Uncertain).then_some(marker)
    }

    pub fn claim(&mut self, marker: &str, now: u64) -> Option<Attempt> {
        let ticket = self.deliveries.get_mut(marker)?;
        let watcher = self.callers.get(&ticket.resolution.thread)?;
        if !watcher.armed
            || watcher.generation != ticket.generation
            || now < ticket.retry_at
            || !matches!(ticket.progress, Progress::Queued | Progress::Uncertain)
        {
            return None;
        }
        let needs_receipt = ticket.progress == Progress::Uncertain;
        ticket.progress = Progress::Uncertain;
        ticket.retry_at = now.saturating_add(5);
        Some(Attempt {
            marker: marker.into(),
            resolution: ticket.resolution.clone(),
            route: watcher.route.clone(),
            generation: watcher.generation,
            needs_receipt,
        })
    }

    /// Whether the thread's caller is still armed in the generation, on the route given. A route
    /// changes only with a new generation, so a matching generation implies a matching route.
    pub fn live(&self, thread: &str, generation: u64, route: &Route) -> bool {
        self.callers
            .get(thread)
            .is_some_and(|w| w.armed && w.generation == generation && w.route == *route)
    }

    pub fn current(&self, attempt: &Attempt) -> bool {
        self.live(&attempt.route.thread, attempt.generation, &attempt.route)
            && self.deliveries.get(&attempt.marker).is_some_and(|t| {
                t.generation == attempt.generation && t.progress == Progress::Uncertain
            })
    }

    pub fn confirm(&mut self, attempt: &Attempt) {
        if self.current(attempt) {
            self.deliveries.get_mut(&attempt.marker).unwrap().progress = Progress::Accepted;
        }
    }

    pub fn refuse(&mut self, attempt: &Attempt) {
        if self.current(attempt) {
            self.deliveries.get_mut(&attempt.marker).unwrap().progress = Progress::Queued;
        }
    }

    pub fn cancel_log(&mut self, log: &str) {
        for ticket in self
            .deliveries
            .values_mut()
            .filter(|t| t.resolution.log == log)
        {
            cancel(ticket);
        }
    }

    pub fn report(&mut self, thread: &str, availability: Availability) {
        if let Some(watcher) = self.callers.get_mut(thread) {
            watcher.availability = availability;
        }
    }

    /// The marker of the adapter's own notification that the prompt carries, for the thread.
    fn notification<'a>(&self, thread: &str, prompt: &'a str) -> Option<&'a str> {
        prompt.lines().next().filter(|marker| {
            self.deliveries
                .get(*marker)
                .is_some_and(|ticket| ticket.resolution.thread == thread)
        })
    }

    pub fn is_notification(&self, thread: &str, prompt: &str) -> bool {
        self.notification(thread, prompt).is_some()
    }

    /// Receives a prompt: `None` where it is not one of the adapter's notifications, and otherwise
    /// whether it is a receipt of a current delivery. A native prompt hook is a receipt too, even
    /// if the RPC acknowledgment is still in flight.
    pub fn receive_prompt(&mut self, thread: &str, prompt: &str) -> Option<bool> {
        let marker = self.notification(thread, prompt)?;
        let Some(watcher) = self.callers.get_mut(thread).filter(|w| w.armed) else {
            return Some(false);
        };
        let Some(ticket) = self
            .deliveries
            .get_mut(marker)
            .filter(|t| t.generation == watcher.generation && t.progress != Progress::Canceled)
        else {
            return Some(false);
        };
        if ticket.progress != Progress::Read {
            ticket.progress = Progress::Accepted;
        }
        watcher.availability = Availability::Available;
        Some(true)
    }

    /// Keeps `turn` as the turn that `thread`'s last prompt started.
    pub fn prompted(&mut self, thread: &str, turn: Option<&str>) {
        if let Some(watcher) = self.callers.get_mut(thread) {
            watcher.turn = turn.map(str::to_owned);
        }
    }

    /// The turn that `thread`'s last prompt started, where the ledger knows it.
    pub fn turn(&self, thread: &str) -> Option<&str> {
        self.callers.get(thread)?.turn.as_deref()
    }

    pub fn cancel_marker(&mut self, marker: &str) {
        if let Some(ticket) = self.deliveries.get_mut(marker) {
            cancel(ticket);
        }
    }

    pub fn availability(&self, thread: &str) -> Availability {
        let Some(watcher) = self.callers.get(thread).filter(|w| w.armed) else {
            return Availability::Unavailable;
        };
        if self
            .deliveries
            .values()
            .any(|t| t.resolution.thread == thread && t.progress == Progress::Uncertain)
        {
            Availability::Uncertain
        } else {
            watcher.availability
        }
    }

    fn disarm(&mut self, thread: &str) {
        if let Some(watcher) = self.callers.get_mut(thread) {
            watcher.armed = false;
            watcher.generation += 1;
            watcher.availability = Availability::Unavailable;
        }
        for ticket in self
            .deliveries
            .values_mut()
            .filter(|t| t.resolution.thread == thread)
        {
            cancel(ticket);
        }
    }

    fn end_session(&mut self, session: &str) {
        let threads: Vec<_> = self
            .callers
            .iter()
            .filter(|(_, w)| w.route.caller.session == session)
            .map(|(id, _)| id.clone())
            .collect();
        for thread in threads {
            self.disarm(&thread);
        }
    }
}

fn cancel(ticket: &mut Ticket) {
    if !matches!(ticket.progress, Progress::Accepted | Progress::Read) {
        ticket.progress = Progress::Canceled;
    }
}

#[cfg(test)]
mod tests;
