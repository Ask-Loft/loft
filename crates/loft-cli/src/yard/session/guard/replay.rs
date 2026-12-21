//! The mode a guard reads for an agent (the Feature "Guard each mode"): its session's event log,
//! as the page server keeps it, merged in time with the events its adapter still holds, which
//! the worker has not yet posted or has posted without being told that the page server kept
//! them. An adapter whose own hooks hear an edit before another path posts it holds the edit with
//! its place in the log ([`HEARD_AFTER`]), where it is heard whenever that post arrives.

use std::collections::BTreeSet;
use std::iter::Peekable;

use serde_json::Value;
use yardlog::guards::Rule;
use yardlog::modes::{Mode, Modes};
use yardlog::{Agent, YardLog, actor::identity, stages};
use yardlog_store::home::Home;

use crate::yard::session::event::Event;
use crate::yard::session::totals;

/// The field of a held event that gives its place in its session's event log, in bytes: what the
/// log held as the adapter heard it ([`logged_so_far`]). It is heard right after that, and a
/// logged start of the call it names, which came later by another path, tells nothing more.
pub const HEARD_AFTER: &str = "heardAfter";

/// How many bytes the event log of `agent`'s session holds, by which a held event is placed.
pub fn logged_so_far(agent: &Agent) -> u64 {
    let key = identity::session_key(&agent.host, &agent.session);
    Home::from_env()
        .and_then(|home| std::fs::metadata(home.events(&key)).ok())
        .map_or(0, |log| log.len())
}

/// The events an adapter still holds of a session, as it gives them when asked: the batch being
/// posted, which the page server may already keep, and those waiting, each oldest first.
pub type Held<'a> = &'a dyn Fn() -> (Vec<Value>, Vec<Value>);

/// How the adapter of an agent's host gives the events it still holds of the agent's session.
pub type Pending = fn(&Agent) -> (Vec<Value>, Vec<Value>);

/// An agent the guards judge, with the events its adapter still holds.
#[derive(Clone, Copy)]
pub struct Subject<'a> {
    pub agent: &'a Agent,
    held: Held<'a>,
}

impl<'a> Subject<'a> {
    /// `agent`, whose adapter gives the events it holds as `held` does.
    pub const fn holding(agent: &'a Agent, held: Held<'a>) -> Self {
        Self { agent, held }
    }

    fn held(&self) -> (Vec<Value>, Vec<Value>) {
        (self.held)()
    }
}

/// What a session's events tell a guard of an agent.
pub struct Replayed {
    pub mode: Mode,
    pub warned_in_stage: bool,
}

/// The mode `subject`'s agent is in, as its session's event log in the machine's home and the events its
/// adapter still holds give it, and whether it was warned of a build with no approved plan in
/// its working stage of `log`, or while it has none.
///
/// A held event is heard in time among the logged ones, after those of its own second, since
/// other events reach the log without passing through the adapter: the person's approval, and
/// the stages and plans `loft yard write` posts. The batch being posted is heard where the log
/// holds every event of it, as kept, and again from the adapter otherwise. A held warning was
/// given in the working stage, since the page server has not yet placed it. A held event with a
/// place in the log is heard there, and the log's own start of the same call is passed over.
pub fn replay(subject: Subject, log: &YardLog) -> Replayed {
    let agent = subject.agent;
    let key = identity::session_key(&agent.host, &agent.session);
    let stage = stages::working_stage(log, agent, None).map(|stage| stage.to_string());
    let home = Home::from_env();
    let (in_flight, waiting) = subject.held();
    let delivered = !in_flight.is_empty()
        && home
            .as_ref()
            .is_some_and(|home| all_logged(home, &key, &in_flight));
    let (placed, held): (Vec<Event>, Vec<Event>) = if delivered { Vec::new() } else { in_flight }
        .iter()
        .chain(&waiting)
        .filter_map(|event| Event::read(event).ok())
        .partition(|event| place(event).is_some());
    let calls: BTreeSet<String> = placed
        .iter()
        .filter_map(|event| event.call().map(str::to_owned))
        .collect();
    let mut placed = placed.into_iter().peekable();
    let mut held = held.into_iter().peekable();
    let mut heard = Heard {
        agent,
        modes: Modes::default(),
        warned_in_stage: false,
    };
    if let Some(home) = &home {
        totals::replay(home, &key, |kept| {
            heard.held_while(&mut placed, |event| place(event) <= Some(kept.offset));
            heard.held_while(&mut held, |event| event.at < kept.event.at);
            let retold = kept.event.kind == "tool.start"
                && kept.event.call().is_some_and(|call| calls.contains(call));
            if !retold {
                heard.hear(&kept.event, kept.stage == stage.as_deref());
            }
        });
    }
    heard.held_while(&mut placed, |_| true);
    heard.held_while(&mut held, |_| true);
    Replayed {
        mode: heard.modes.mode(agent),
        warned_in_stage: heard.warned_in_stage,
    }
}

/// The mode machine of a session's agents as a guard replays it, and whether `agent` was warned.
struct Heard<'a> {
    agent: &'a Agent,
    modes: Modes,
    warned_in_stage: bool,
}

impl Heard<'_> {
    fn hear(&mut self, event: &Event, in_stage: bool) {
        if let Some(input) = crate::yard::session::modes::input(event) {
            self.modes.apply(&event.agent(), input, event.at);
        }
        self.warned_in_stage |= event.kind == "guard"
            && event.posted["rule"] == Rule::BuildWithoutPlan.name()
            && event.agent() == *self.agent
            && in_stage;
    }

    /// Hears each of the `held` events, in order, up to the first that is not `due`.
    fn held_while(
        &mut self,
        held: &mut Peekable<impl Iterator<Item = Event>>,
        due: impl Fn(&Event) -> bool,
    ) {
        while let Some(event) = held.next_if(&due) {
            self.hear(&event, true);
        }
    }
}

/// The place in its session's event log a held `event` was given, where it was given one.
fn place(event: &Event) -> Option<u64> {
    event.posted[HEARD_AFTER].as_u64()
}

/// Whether session `key`'s event log holds every event of `batch`.
fn all_logged(home: &Home, key: &str, batch: &[Value]) -> bool {
    let mut logged = BTreeSet::new();
    totals::replay(home, key, |kept| {
        logged.insert(heard_as(&kept.event));
    });
    batch
        .iter()
        .filter_map(|event| Event::read(event).ok())
        .all(|event| logged.contains(&heard_as(&event)))
}

/// What tells one event of a session from another as the mode machine hears it: its time, its
/// kind, its agent, the tool call it names and the answer it gives.
fn heard_as(event: &Event) -> String {
    format!(
        "{} {} {:?} {} {}",
        event.at,
        event.kind,
        event.agent(),
        event.posted["call"],
        event.posted["changed"]
    )
}
