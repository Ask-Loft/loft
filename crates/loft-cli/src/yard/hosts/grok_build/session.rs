//! What the provider keeps of a session between its hooks, in a file of the client's own host, and
//! its way to the page server. Both clients run a process for each hook and nothing between
//! them, so each hook posts what waits before it ends, within a second. What a hook is answered
//! never hangs on either: a state that cannot be saved and a page server that does not answer
//! leave a refusal standing.

use std::fs;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use loft_ports::lock;
use loft_ports::sync::{create_if_absent, remove_if_present, replace_synced};
use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::actor::identity::is_session_id;
use yardlog_store::home::Home;

use super::DESKTOP;
use super::deadline::{left, taken, within};
use super::event::Event;
use super::hook::Hook;
use crate::yard::commands::task;
use crate::yard::failure::Failure;
use crate::yard::hosts::receipt::{self, Untaken};
use crate::yard::hosts::translator::{Observation, Scene};
use crate::yard::page::{self, post};
use crate::yard::serve;
use crate::yard::session::adapter_state::{self, LOCK};
pub use state::State;
use state::{Taken, moment, observed};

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

/// How many locks the shell calls of a session share, so that two calls seldom wait for each other.
const STARTING: u64 = 16;

/// The lock, in the session's directory, under which the shell call `call` is judged and its runs of
/// declared checks start. A client may tell two hooks of one call at once: the second finds what the
/// first kept. It is taken before Yard Log's lock and the state's, never under either, and waited for
/// as long as Yard Log is, since whoever holds it waits for that alone.
fn starting_lock(call: &str) -> String {
    let mut hasher = DefaultHasher::new();
    call.hash(&mut hasher);
    format!("starting-{}.lock", hasher.finish() % STARTING)
}

/// The file that says, in a session's directory, that its main agent no longer works where the
/// state names: its conversation ended or is another agent's now, or it left for a tree that does
/// not use Loft. It is written with no wait for the state, which may not read.
const REVOKED: &str = "revoked";

/// What the file holds where the conversation ended, rather than nothing.
const ENDED: &[u8] = b"ended";

/// What is recorded of an Agents Window session that started in the foreground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifetime {
    /// Its main agent works on.
    Runs,
    /// Its conversation ended.
    Ended,
    /// Its conversation is another agent's now, or left for a tree that does not use Loft.
    Left,
}

/// The files of one session of a client's host.
pub struct Session {
    /// The session's id in the Agents Window, whose record names it; none in the Terminal UI.
    id: Option<String>,
    /// None where the machine has no home or the id is no session's, and nothing can be kept.
    dir: Option<PathBuf>,
}

impl Session {
    pub fn of(host: &str, session: &str) -> Self {
        let home = Home::from_env();
        // An id no session can have would lead to another's files, or out of the home.
        let home = home.filter(|_| is_session_id(session));
        Self {
            id: (host == DESKTOP).then(|| session.to_owned()),
            dir: home.map(|home| home.dir().join(host).join(session)),
        }
    }

    /// What came of the session since it started in the foreground; none where no such start of this
    /// very session is recorded.
    pub fn lifetime(&self) -> Option<Lifetime> {
        let state = self.stored().ok()?;
        state.dir().and(state.foreground())?;
        // Read after the state, so that an end meanwhile is seen.
        Some(match self.is_revoked() {
            false => Lifetime::Runs,
            true if self.is_ended() => Lifetime::Ended,
            true => Lifetime::Left,
        })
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
        let dir = self.dir.as_ref();
        dir.is_none_or(|dir| self.stored().is_err() && !dir.join(REVOKED).exists())
    }

    /// The state as it is stored, or an empty one where it is another session's.
    fn stored(&self) -> Result<State, String> {
        let dir = self.dir.as_deref();
        let state = dir.map_or_else(|| Ok(State::default()), adapter_state::read)?;
        let foreign = self.is_foreign(&state);
        Ok(if foreign { State::default() } else { state })
    }

    /// Whether `state`, found where this session's lies, is one of another id: the file system
    /// takes the two for one name.
    fn is_foreign(&self, state: &State) -> bool {
        let foreground = state.foreground();
        foreground.is_some() && foreground != self.id.as_deref()
    }

    /// Changes the state under its lock, had by `until`, and saves it where it changed: gives what
    /// the change came to, none where the state cannot be locked or read, and whether it is saved.
    /// State that does not read as one is left as it is, and so is another session's.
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
            let own = !self.is_foreign(&state);
            own.then_some((dir, locked, state, whole))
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
    /// still reads, so that no event that waits is lost with the rest. Nothing else is kept of a
    /// session in which Yard Client `waits` to be asked.
    pub fn place(&self, dir: &str, waits: bool) -> bool {
        let id = self.id.as_deref();
        let starts = |state: &mut State| state.starts_in(dir, id, waits);
        self.update_read(adapter_state::recovered, within(STATE_WITHIN), starts);
        self.restore(dir);
        let state = self.read();
        state.dir() == Some(dir) && state.foreground() == id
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
    fn displace(&self) -> bool {
        self.update(within(STATE_WITHIN), |state| state.works_in(None))
            .1
    }

    /// Takes no later hook for one of the main agent where the state says it works, until that agent
    /// says anew, and gives whether that will hold. Nothing else of the state changes, so
    /// what waits to be posted does. A session no hook placed, by a state that reads, has none to
    /// revoke.
    pub fn revoke(&self) -> bool {
        // A mark that is there says it already, an end's too, which stays one.
        self.mark(|mark| create_if_absent(mark).is_ok())
    }

    /// [`Self::revoke`] where the main agent's conversation ended, which may still have work to settle:
    /// one revoked before, whose start in the foreground is recorded, ended all the same.
    pub fn end(&self) -> bool {
        let ended = |mark: &Path| replace_synced(mark, ENDED, true).is_ok();
        let mark = self.dir.as_ref().map(|dir| dir.join(REVOKED));
        match mark.filter(|mark| mark.exists()) {
            Some(mark) => self.lifetime() != Some(Lifetime::Left) || ended(&mark),
            None => self.mark(ended),
        }
    }

    /// Where the main agent of a conversation that ended had worked.
    pub fn ended_in(&self) -> Option<String> {
        let ended = self.is_ended().then(|| self.stored().ok())??;
        ended.dir().map(str::to_owned)
    }

    /// Whether the session is marked as ended.
    fn is_ended(&self) -> bool {
        let mark = self.dir.as_ref().map(|dir| fs::read(dir.join(REVOKED)));
        mark.is_some_and(|mark| mark.is_ok_and(|mark| mark == ENDED))
    }

    /// Marks the session as `write` does the file it is given, or else forgets where the main agent
    /// works, and gives whether either was done.
    fn mark(&self, write: impl FnOnce(&Path) -> bool) -> bool {
        let Some(session) = &self.dir else {
            return true;
        };
        let placed = self.stored().map_or(true, |state| state.dir().is_some());
        !placed || write(&session.join(REVOKED)) || self.displace()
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
        let starting = hook.starts_shell().zip(self.dir.as_ref());
        let starting =
            starting.and_then(|(call, dir)| lock::lock(&dir.join(starting_lock(call))).ok());
        if starting.is_some() {
            // Another hook of the very call may have started its runs meanwhile.
            seen = self.read();
        }
        // The Terminal UI names a turn as it starts and ends alone.
        let under_way = seen.under_way().filter(|_| hook.event != Event::Prompt);
        let turn = hook.turn.or(under_way).map(str::to_owned);
        let launch = hook.call.as_mut().and_then(|call| call.launch.take());
        let moment = moment(&mut hook);
        let observation = Observation {
            launch,
            ..observed(scene, turn.as_deref(), moment)
        };
        let held = || self.held();
        let mut prepared = Some(seen.prepare(&observation, &held));
        let mut take = |state: &mut State| {
            let prepared = prepared.take().expect("a hook is recorded once");
            state.take(&hook, scene, prepared)
        };
        // A prompt that names the main agent says where it works, and repairs the state, as a start.
        let recorded = if hook.places_main_agent() {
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
        self.read().held()
    }

    /// Posts what waits to the page server that runs, one hook at a time and in order: first a
    /// batch whose answer an earlier hook never had. What is not taken by `until`, or within the
    /// time a post has, waits for the next hook.
    pub fn post(&self, until: Duration) {
        let until = until.min(within(POST_WITHIN));
        let Some(home) = Home::from_env() else {
            return;
        };
        // With no page server the events wait, none of them in flight.
        if !matches!(page::running(&home), Ok(Some(_))) {
            return;
        }
        self.post_by(until, |batch, left| {
            let answer = post::answer(&home, "/api/events", &json!(batch), left)?;
            receipt::untaken(&home, batch, &answer)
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
            let (batch, saved) = self.update(until, State::detach);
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
            let (more, saved) = self.update(until, |state| state.settle(&untaken));
            if !saved || more != Some(true) || !untaken.again.is_empty() {
                return;
            }
        }
    }
}

/// Joins the page server for `agent`, which works in `dir`, as far as it can within the time a
/// start has: the agent's Yard Log needs no page server. A deliberate stop stays in effect.
pub fn join(agent: &Agent, dir: &str, port: u16) {
    let _ = serve::join(agent, Path::new(dir), port, JOIN_WITHIN);
}

/// Returns the active tasks of `agent`, whose work in `dir` ended, to open, in each worktree it
/// worked in that is still there. Its Yard Logs take it or not, and the hook is answered all the
/// same.
pub fn release(agent: &Agent, dir: &str, port: u16) {
    task::release(agent, Path::new(dir), port);
}

/// By when a hook that starts to record now has saved and posted what it will.
pub fn deadline() -> Duration {
    within(HOOK_WITHIN)
}

mod state;
#[cfg(test)]
mod tests;
