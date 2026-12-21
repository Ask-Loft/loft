//! What the provider keeps of a session between its hooks, in a file of the client's own host, and
//! its way to the page server. Both clients run a process for each hook and nothing between
//! them, so each hook posts what waits before it ends, within a second. What a hook is answered
//! never hangs on either: a state that cannot be saved and a page server that does not answer
//! leave a refusal standing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use loft_ports::sync::{remove_if_present, replace_synced};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::guards::Response;
use yardlog_store::home::Home;

use super::call::Moved;
use super::deadline::{left, taken, within};
use super::hook::{Event, Hook, Named};
use crate::yard::commands::task;
use crate::yard::failure::Failure;
use crate::yard::hosts::outbox::Outbox;
use crate::yard::hosts::receipt::{self, Untaken};
use crate::yard::hosts::translator::{self, Activity, Moment, Observation, Prepared, Scene, Work};
use crate::yard::page::{self, post};
use crate::yard::serve;
use crate::yard::session::adapter_state::{self, LOCK};

/// The longest a session start waits for the session's state.
const STATE_WITHIN: Duration = Duration::from_secs(1);

/// The longest a hook takes to post what waits.
const POST_WITHIN: Duration = Duration::from_secs(1);

/// The longest any other hook takes to save what it came to and then to post what waits. Saving
/// may take all of it, since what is not saved is lost, and what is not posted waits.
const HOOK_WITHIN: Duration = Duration::from_secs(2);

/// The longest a session start waits for the page server to run: the Terminal UI ends the hook
/// after 5 seconds.
const JOIN_WITHIN: Duration = Duration::from_secs(3);

/// The lock under which one hook of the session at a time posts, in the session's directory.
const POSTING: &str = "posting.lock";

/// The file that says, in a session's directory, that its main agent no longer works where the
/// state names: its conversation is another agent's now, or it left for a tree that does not use
/// Loft. It is written with no wait for the state, which may not read.
const REVOKED: &str = "revoked";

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
    let guarded = matches!(moment, Moment::ToolStart(..) | Moment::ToolEnd(..));
    Observation {
        turn,
        guarded,
        ..Observation::new(scene, moment)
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

    /// Whether `hook`, which the session has yet to take in, ends the main agent's work: as its
    /// session ends, or where the person interrupted the very turn under way. A stop that names no
    /// turn, or one that is over, may come late and says nothing of the work under way.
    fn ends_work(&self, hook: &Hook) -> bool {
        let turn = hook.turn.is_some() && self.turn.as_ref().is_none_or(|turn| turn.open);
        match hook.event {
            Event::SessionEnd => true,
            Event::Interrupted => turn && self.under_way().is_none_or(|own| Some(own) == hook.turn),
            _ => false,
        }
    }

    /// Takes in `hook` as `prepared`, and gives what it came to.
    fn take(&mut self, hook: &Hook, scene: &Scene, prepared: Prepared) -> Result<Taken, Failure> {
        let ended = self.ends_work(hook);
        let refused = self.taken(hook, scene, prepared)?;
        Ok(Taken { refused, ended })
    }

    /// Takes in `hook` as `prepared`, and gives the words of a guard's refusal of its call.
    fn taken(
        &mut self,
        hook: &Hook,
        scene: &Scene,
        prepared: Prepared,
    ) -> Result<Option<String>, Failure> {
        let call = hook.call.as_ref().and_then(|call| call.tool.call());
        let over = self.over.iter().find(|over| Some(&*over.call) == call);
        let over = over.map(|over| over.refused);
        match hook.event {
            Event::Stop | Event::Interrupted => {
                // An interruption that names no turn may be one of a turn before: the turn under
                // way, where it has a name, has an end of its own to come. A stop with none ends
                // it, as a client gives one while its session ends.
                let unsaid = hook.event == Event::Interrupted && hook.turn.is_none();
                if !(unsaid && self.under_way().is_some()) && self.stops(hook.turn) {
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
            Event::Tool(Moved::Ran | Moved::Failed) if over.is_some() => return Ok(None),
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
            if refused.is_some() || hook.event != Event::Tool(Moved::Begins) {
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

/// What a hook of the main agent came to.
pub struct Taken {
    /// The words of a guard's refusal of its call.
    pub refused: Option<String>,
    /// Whether it ended the agent's work: its session, or the turn under way by an interruption.
    pub ended: bool,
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
    /// so that no lock is needed to look. It names no directory of a main agent whose conversation
    /// is another's now.
    pub fn read(&self) -> State {
        let mut state = self.stored().unwrap_or_default();
        if self.is_revoked() {
            state.works_in(None);
        }
        state
    }

    fn is_revoked(&self) -> bool {
        let revoked = |dir: &PathBuf| !matches!(dir.join(REVOKED).try_exists(), Ok(false));
        self.dir.as_ref().is_some_and(revoked)
    }

    /// Whether nothing can tell where the session's main agent works, though it may have said: the
    /// state cannot be read, or the machine has no home for one. A session with no state is not
    /// lost: none was placed. Nor is one whose conversation left the tree it was in.
    pub fn is_lost(&self) -> bool {
        let left = |dir: &PathBuf| dir.join(REVOKED).exists();
        let kept = self.dir.is_some() && self.stored().is_ok();
        !kept && !self.dir.as_ref().is_some_and(left)
    }

    /// The state as it is stored.
    fn stored(&self) -> Result<State, String> {
        let dir = self.dir.as_deref();
        dir.map_or_else(|| Ok(State::default()), adapter_state::read)
    }

    /// Changes the state under its lock, had by `until`, and saves it where it changed: gives what
    /// the change came to, none where the state cannot be locked or read, and whether it is saved.
    /// State that does not read as one is left as it is.
    fn update<R>(
        &self,
        until: Duration,
        change: impl FnOnce(&mut State) -> R,
    ) -> (Option<R>, bool) {
        let read = |dir: &Path| adapter_state::read(dir).map(|state| (state, true));
        self.update_read(read, until, change)
    }

    /// Changes the state as [`Self::update`] does, as `read` reads it, and writes one that did not
    /// read whole even where the change leaves it as it was read.
    fn update_read<R>(
        &self,
        read: impl FnOnce(&Path) -> Result<(State, bool), String>,
        until: Duration,
        change: impl FnOnce(&mut State) -> R,
    ) -> (Option<R>, bool) {
        let locked = self.dir.as_deref().and_then(|dir| {
            let locked = taken(&dir.join(LOCK), until)?;
            let (state, whole) = read(dir).ok()?;
            Some((dir, locked, state, whole))
        });
        let Some((dir, _locked, mut state, whole)) = locked else {
            return (None, false);
        };
        let before = state.clone();
        let result = change(&mut state);
        let stands = whole && state == before;
        let saved = stands || adapter_state::write(dir, &state).is_ok();
        (Some(result), saved)
    }

    /// Keeps `dir` as where the main agent works, as the session's start says beyond doubt, and
    /// gives whether later hooks will find it there. A malformed state is replaced by what of it
    /// still reads, so that no event that waits is lost with the rest.
    pub fn place(&self, dir: &str) -> bool {
        let works = |state: &mut State| state.works_in(Some(dir));
        self.update_read(adapter_state::recovered, within(STATE_WITHIN), works);
        self.restore(dir);
        self.read().dir() == Some(dir)
    }

    /// Takes the state at its word again once it names `dir`, where the main agent said anew that
    /// it works: one that could not be saved names a tree the agent may have left.
    fn restore(&self, dir: &str) {
        if self.stored().is_ok_and(|state| state.dir() == Some(dir))
            && let Some(session) = &self.dir
        {
            let _ = remove_if_present(&session.join(REVOKED));
        }
    }

    /// Forgets where the main agent works, and gives whether it is forgotten.
    pub fn displace(&self) -> bool {
        self.update(within(STATE_WITHIN), |state| state.works_in(None))
            .1
    }

    /// Takes no later hook for one of the main agent where the state says it works, until that agent
    /// says anew, and gives whether that will hold. Nothing else of the state changes, so
    /// what waits to be posted does. A session no hook placed, by a state that reads, has none to
    /// revoke.
    pub fn revoke(&self) -> bool {
        let Some(session) = &self.dir else {
            return true;
        };
        let placed = self.stored().map_or(true, |state| state.dir().is_some());
        !placed || replace_synced(&session.join(REVOKED), b"", true).is_ok() || self.displace()
    }

    /// Records `hook` of the main agent in `scene` by `until`, and gives what it came to, by the
    /// state as it was `seen` where it can be neither changed nor saved.
    pub fn record(
        &self,
        mut hook: Hook,
        scene: &Scene,
        mut seen: State,
        until: Duration,
    ) -> Result<Taken, Failure> {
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
        // A prompt that names the main agent says where it works, and repairs the state, as a start.
        let recorded = if hook.event == Event::Prompt && hook.named == Named::Main {
            let recorded = self.update_read(adapter_state::recovered, until, &mut take);
            self.restore(scene.dir());
            recorded.0
        } else {
            self.update(until, &mut take).0
        };
        recorded.unwrap_or_else(|| take(&mut seen))
    }

    /// The events the session has yet to post, as the guards ask an adapter for them.
    pub fn held(&self) -> (Vec<Value>, Vec<Value>) {
        let state = self.read();
        (state.outbox.in_flight, state.outbox.events)
    }

    /// Posts what waits to the page server that runs, one hook at a time and in order: first a
    /// batch whose answer an earlier hook never had. What is not taken by `until`, or within the
    /// time a post has, waits for the next hook.
    pub fn post(&self, until: Duration) {
        let until = until.min(within(POST_WITHIN));
        let Some(home) = Home::from_env() else {
            return;
        };
        let Ok(Some(server)) = page::running(&home) else {
            return;
        };
        self.post_by(until, |batch, left| {
            let body = json!(batch);
            match post::deliver(&home, server.port, "/api/events", &body, left) {
                post::Delivery::Answered(200, answer) => receipt::untaken(&home, batch, &answer),
                _ => None,
            }
        });
    }

    /// Posts what waits through `deliver`, which is given a batch and the time left for it, and
    /// gives what the page server did not take of it, or none where its receipt says nothing.
    /// Every wait of it ends by the one deadline `until`. A batch not posted by then, one with no
    /// receipt and one whose receipt cannot be saved by then stay in flight, to be posted again
    /// as they are, as does what the page server may yet take of a batch.
    fn post_by(
        &self,
        until: Duration,
        mut deliver: impl FnMut(&[Value], Duration) -> Option<Untaken>,
    ) {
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
            let Some(untaken) = deliver(&batch, left) else {
                return;
            };
            let (_, saved) = self.update(until, |state| state.outbox.settle_by(&untaken));
            if !saved || !untaken.again.is_empty() {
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
        (Event::Interrupted, _) => Moment::TurnInterrupted,
        (Event::Tool(Moved::Begins), Some(call)) => {
            let work = std::mem::replace(&mut call.work, Work::Other);
            Moment::ToolStart(call.tool, work)
        }
        (Event::Tool(_), Some(call)) => Moment::ToolEnd(call.tool, call.ended),
        _ => Moment::SessionStart,
    }
}

/// Joins the page server for `agent`, which works in `dir`, as far as it can within the time a
/// start has: the agent's Yard Log needs no page server. A deliberate stop stays in effect.
pub fn join(agent: &Agent, dir: &str, port: u16) {
    let _ = serve::join(agent, Path::new(dir), port, JOIN_WITHIN);
}

/// Returns the active tasks of `agent`, whose work in `dir` ended, to open. Its Yard Log takes it
/// or not, and the hook is answered all the same.
pub fn release(agent: &Agent, dir: &str, port: u16) {
    let _ = task::release(agent, Path::new(dir), port);
}

/// By when a hook that starts to record now has saved and posted what it will.
pub fn deadline() -> Duration {
    within(HOOK_WITHIN)
}

#[cfg(test)]
mod tests;
