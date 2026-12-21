//! What the provider keeps of a session between its hooks, in a file of the client's own host, and
//! its way to the page server. Both clients run a process for each hook and nothing between
//! them, so each hook posts what waits before it ends, within a second. What a hook is answered
//! never hangs on either: a state that cannot be saved and a page server that does not answer
//! leave a refusal standing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use loft_ports::clock::Clock as _;
use loft_ports::lock::{self, Locked};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::guards::Response;
use yardlog_store::home::Home;

use super::hook::{Event, Hook};
use crate::yard::failure::Failure;
use crate::yard::hosts::outbox::Outbox;
use crate::yard::hosts::translator::{self, Activity, Moment, Observation, Prepared, Scene, Work};
use crate::yard::page::{self, post};
use crate::yard::serve;
use crate::yard::session::adapter_state::{self, LOCK};

/// The longest a hook waits for the session's state.
const STATE_WITHIN: Duration = Duration::from_secs(1);

/// The longest a hook takes to post what waits.
const POST_WITHIN: Duration = Duration::from_secs(1);

/// The longest a session start waits for the page server to run: the Terminal UI ends the hook
/// after 5 seconds.
const JOIN_WITHIN: Duration = Duration::from_secs(3);

/// How often a hook tries again for a lock another holds.
const AGAIN: Duration = Duration::from_millis(10);

/// The lock under which one hook of the session at a time posts, in the session's directory.
const POSTING: &str = "posting.lock";

/// The most calls a session remembers as over.
const OVER: usize = 64;

/// What the provider keeps of a session.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The events yet to be posted, their fields beside the provider's own.
    #[serde(flatten)]
    outbox: Outbox,
    /// What the Yard translator keeps of the session.
    #[serde(flatten)]
    activity: Activity,
    /// The directory the session's main agent works in, by its real path, as its start or its last
    /// prompt gave it. The Agents Window tells its main agent apart only as a conversation
    /// starts: this is what is known of it afterwards.
    dir: Option<String>,
    turn: Option<Turn>,
    /// The calls that ended, oldest first, so that what a client tells of one again adds nothing.
    over: Vec<Over>,
}

/// The session's latest turn.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Turn {
    id: Option<String>,
    open: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Over {
    call: String,
    /// Whether a guard refused it, so that it never ran.
    refused: bool,
}

/// An observation of the session's main agent in `scene`, during `turn`. The guards judge its tool
/// calls; neither client's hooks are asked to hold a turn open.
fn observed<'a>(scene: &'a Scene, turn: Option<&'a str>, moment: Moment<'a>) -> Observation<'a> {
    Observation {
        scene,
        turn,
        planning: None,
        at: None,
        kept_going: None,
        guarded: matches!(moment, Moment::ToolStart(..) | Moment::ToolEnd(..)),
        model: None,
        usage: None,
        moment,
    }
}

impl State {
    /// Where the session's main agent is known to work.
    pub fn dir(&self) -> Option<&str> {
        self.dir.as_deref()
    }

    fn works_in(&mut self, dir: Option<&str>) {
        self.dir = dir.map(str::to_owned);
    }

    /// Reads the facts of `observation` against what the session keeps and has yet to post.
    fn prepare<'a>(
        &self,
        observation: &'a Observation<'a>,
        held: &dyn Fn() -> (Vec<Value>, Vec<Value>),
    ) -> Prepared<'a> {
        translator::prepare(observation, &self.activity, held)
    }

    /// The turn under way, by its id.
    fn under_way(&self) -> Option<&str> {
        let turn = self.turn.as_ref().filter(|turn| turn.open)?;
        turn.id.as_deref()
    }

    /// Queues `events`, each under an id of its own, by which the page server keeps one posted
    /// again only once.
    fn keep(&mut self, mut events: Vec<Value>) {
        for event in &mut events {
            event["eventId"] = json!(uuid::Uuid::new_v4().to_string());
        }
        self.outbox.keep(events);
    }

    /// Ends the turn under way, where one is.
    fn end_turn(&mut self, scene: &Scene) -> Result<(), Failure> {
        let Some(turn) = self.turn.as_mut().filter(|turn| turn.open) else {
            return Ok(());
        };
        turn.open = false;
        let id = turn.id.clone();
        let ending = observed(scene, id.as_deref(), Moment::TurnEnd);
        let nothing = || (Vec::new(), Vec::new());
        let ended = self.prepare(&ending, &nothing);
        let ended = ended.translate(&mut self.activity)?;
        self.keep(ended.events);
        Ok(())
    }

    /// Whether a stop of the turn `id` ends a turn of the session. A client may tell of a turn's
    /// end late, twice, or once more with no turn named as its session ends.
    fn stops(&mut self, id: Option<&str>) -> bool {
        match (&self.turn, id) {
            (Some(turn), Some(id)) => turn.open && turn.id.as_deref().is_none_or(|own| own == id),
            (Some(turn), None) => turn.open,
            // The hook was installed in the middle of a turn.
            (None, Some(id)) => {
                self.begins(Some(id));
                true
            }
            (None, None) => false,
        }
    }

    fn begins(&mut self, id: Option<&str>) {
        self.turn = Some(Turn {
            id: id.map(str::to_owned),
            open: true,
        });
    }

    /// Takes in `hook` as `prepared`, and gives the words of a guard's refusal of its call.
    fn take(
        &mut self,
        hook: &Hook,
        scene: &Scene,
        prepared: Prepared,
    ) -> Result<Option<String>, Failure> {
        let call = hook.call.as_ref().and_then(|call| call.tool.call());
        let over = self.over.iter().find(|over| Some(&*over.call) == call);
        let over = over.map(|over| over.refused);
        match hook.event {
            Event::Stop => {
                if self.stops(hook.turn) {
                    self.end_turn(scene)?;
                }
                return Ok(None);
            }
            Event::Prompt => {
                let again = hook.turn.is_some() && self.under_way() == hook.turn;
                if again {
                    return Ok(None);
                }
                // A prompt sent while a turn runs replaces the turn, which no hook then ends.
                self.end_turn(scene)?;
                self.begins(hook.turn);
                self.works_in(Some(scene.dir()));
            }
            Event::SessionEnd => self.end_turn(scene)?,
            Event::ToolEnd if over.is_some() => return Ok(None),
            _ => {}
        }
        let translated = prepared.translate(&mut self.activity)?;
        let refused = translated
            .judged
            .filter(|judged| judged.response() == Response::Refuse);
        if refused.is_none() || over != Some(true) {
            self.keep(translated.events);
        }
        if let Some(call) = call {
            self.over.retain(|over| over.call != call);
            if refused.is_some() || hook.event == Event::ToolEnd {
                let refused = refused.is_some();
                let call = call.to_owned();
                self.over.push(Over { call, refused });
                let more = self.over.len().saturating_sub(OVER);
                self.over.drain(..more);
            }
        }
        Ok(refused.map(|judged| judged.breach.message()))
    }
}

/// The files of one session of a client's host.
pub struct Session {
    /// None where the machine has no home, and nothing can be kept.
    dir: Option<PathBuf>,
}

impl Session {
    pub fn of(host: &str, session: &str) -> Self {
        let home = Home::from_env();
        Self {
            dir: home.map(|home| home.dir().join(host).join(session)),
        }
    }

    /// The state as it is now, or an empty one where there is none to read. It is replaced whole,
    /// so that no lock is needed to look.
    pub fn read(&self) -> State {
        let dir = self.dir.as_deref();
        dir.and_then(|dir| adapter_state::read(dir).ok())
            .unwrap_or_default()
    }

    /// Changes the state under its lock, had by `until`, and saves it where it changed: gives what
    /// the change came to, none where the state cannot be locked or read, and whether it is saved.
    /// State that does not read as one is left as it is.
    fn update<R>(
        &self,
        until: Duration,
        change: impl FnOnce(&mut State) -> R,
    ) -> (Option<R>, bool) {
        let locked = self.dir.as_deref().and_then(|dir| {
            let locked = taken(&dir.join(LOCK), until)?;
            let state: State = adapter_state::read(dir).ok()?;
            Some((dir, locked, state))
        });
        let Some((dir, _locked, mut state)) = locked else {
            return (None, false);
        };
        let before = state.clone();
        let result = change(&mut state);
        let saved = state == before || adapter_state::write(dir, &state).is_ok();
        (Some(result), saved)
    }

    /// Keeps `dir` as where the main agent works, or forgets it.
    pub fn place(&self, dir: Option<&str>) {
        self.update(within(STATE_WITHIN), |state| state.works_in(dir));
    }

    /// Records `hook` of the main agent in `scene`, and gives the words of a guard's refusal of its
    /// call, by the state as it was `seen` where it can be neither changed nor saved.
    pub fn record(
        &self,
        mut hook: Hook,
        scene: &Scene,
        mut seen: State,
    ) -> Result<Option<String>, Failure> {
        // The Terminal UI names a turn as it starts and ends alone.
        let under_way = seen.under_way().filter(|_| hook.event != Event::Prompt);
        let turn = hook.turn.or(under_way).map(str::to_owned);
        let moment = moment(&mut hook);
        let observation = observed(scene, turn.as_deref(), moment);
        let held = || self.held();
        let mut prepared = Some(seen.prepare(&observation, &held));
        let mut take = |state: &mut State| {
            let prepared = prepared.take().expect("a hook is recorded once");
            state.take(&hook, scene, prepared)
        };
        let (recorded, _) = self.update(within(STATE_WITHIN), &mut take);
        recorded.unwrap_or_else(|| take(&mut seen))
    }

    /// The events the session has yet to post, as the guards ask an adapter for them.
    pub fn held(&self) -> (Vec<Value>, Vec<Value>) {
        let state = self.read();
        (state.outbox.in_flight, state.outbox.events)
    }

    /// Posts what waits to the page server that runs, one hook at a time and in order: first a
    /// batch whose answer an earlier hook never had. What is not taken in time waits for the next
    /// hook.
    pub fn post(&self) {
        let until = within(POST_WITHIN);
        let Some(home) = Home::from_env() else {
            return;
        };
        let Ok(Some(server)) = page::running(&home) else {
            return;
        };
        self.post_by(until, |batch, left| {
            let answer = post::deliver(&home, server.port, "/api/events", batch, left);
            matches!(answer, post::Delivery::Answered(200, _))
        });
    }

    /// Posts what waits through `deliver`, which is given a batch and the time left for it. Every
    /// wait of it ends by the one deadline `until`. A batch not posted by then, or whose answer
    /// cannot be saved by then, stays in flight, to be posted again as it is.
    fn post_by(&self, until: Duration, mut deliver: impl FnMut(&Value, Duration) -> bool) {
        let Some(dir) = &self.dir else {
            return;
        };
        let Some(_posting) = taken(&dir.join(POSTING), until) else {
            return;
        };
        for _ in 0..2 {
            if left(until).is_zero() {
                return;
            }
            let (batch, saved) = self.update(until, |state| state.outbox.detach());
            let Some(batch) = batch.flatten().filter(|_| saved) else {
                return;
            };
            let left = left(until);
            if left.is_zero() {
                return;
            }
            let accepted = deliver(&json!(batch), left);
            self.update(until, |state| state.outbox.settle(accepted));
            if !accepted {
                return;
            }
        }
    }
}

/// What `hook` of the session's main agent reports, with the work of its call taken out of it.
fn moment<'a>(hook: &mut Hook<'a>) -> Moment<'a> {
    match (hook.event, &mut hook.call) {
        (Event::SessionEnd, _) => Moment::SessionEnd,
        (Event::Prompt, _) => Moment::TurnStart,
        (Event::Stop, _) => Moment::TurnEnd,
        (Event::ToolStart, Some(call)) => {
            let work = std::mem::replace(&mut call.work, Work::Other);
            Moment::ToolStart(call.tool, work)
        }
        (Event::ToolEnd, Some(call)) => Moment::ToolEnd(call.tool, call.ended),
        _ => Moment::SessionStart,
    }
}

/// Joins the page server for `agent`, which works in `dir`, as far as it can within the time a
/// start has: the agent's Yard Log needs no page server. A deliberate stop stays in effect.
pub fn join(agent: &Agent, dir: &str, port: u16) {
    let _ = serve::join(agent, Path::new(dir), port, JOIN_WITHIN);
}

/// The time `long` from now, by which something must end.
fn within(long: Duration) -> Duration {
    crate::yard::clock().elapsed() + long
}

/// The time left until `until`.
fn left(until: Duration) -> Duration {
    until.saturating_sub(crate::yard::clock().elapsed())
}

/// The lock on `path`, tried once and then again up to `until`: none where another holds it all
/// that while, or where it cannot be had at all.
fn taken(path: &Path, until: Duration) -> Option<Locked> {
    loop {
        if let Some(locked) = lock::try_lock(path).ok()? {
            return Some(locked);
        }
        let left = left(until);
        if left.is_zero() {
            return None;
        }
        crate::yard::clock().wait(AGAIN.min(left));
    }
}

#[cfg(test)]
mod tests;
