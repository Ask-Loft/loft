//! What the provider keeps of a session of either client: the files every provider keeps of one
//! ([`native::session`]), and beside them the mark that a conversation's main agent works on no longer,
//! by which the Agents Window's callers are known.

use std::fs;
use std::path::Path;
use std::time::Duration;

use loft_ports::sync::{create_if_absent, remove_if_present, replace_synced};
use serde_json::Value;

use super::DESKTOP;
use super::state::State;
use crate::yard::hosts::native::report::Report;
use crate::yard::hosts::native::session::deadline;
use crate::yard::hosts::native::{self, Request, within};
use crate::yard::hosts::translator::Scene;

/// The longest a session start waits for the session's state.
const STATE_WITHIN: Duration = Duration::from_secs(1);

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
    files: native::session::Session<State>,
}

impl Session {
    pub fn of(host: &str, session: &str) -> Self {
        Self {
            id: (host == DESKTOP).then(|| session.to_owned()),
            files: native::session::Session::of(host, session),
        }
    }

    /// What came of the session since it started in the foreground; none where no such start of this
    /// very session is recorded.
    pub fn lifetime(&self) -> Option<Lifetime> {
        let state = self.files.stored().ok()?;
        state.dir().and(state.foreground())?;
        // Read after the state, so that an end meanwhile is seen.
        Some(match self.is_revoked() {
            false => Lifetime::Runs,
            true if self.is_ended() => Lifetime::Ended,
            true => Lifetime::Left,
        })
    }

    /// The state as it is now, or an empty one where there is none to read. It names no directory of a
    /// main agent whose conversation is another's now.
    pub fn read(&self) -> State {
        let mut state = self.files.read();
        if self.is_revoked() {
            state.works_in(None);
        }
        state
    }

    fn is_revoked(&self) -> bool {
        let revoked = |dir: &Path| !matches!(dir.join(REVOKED).try_exists(), Ok(false));
        self.files.dir().is_some_and(revoked)
    }

    /// Whether nothing can tell where the session's main agent works, though it may have said: the
    /// state cannot be read, or the machine has no home for one. A session with no state is not
    /// lost: none was placed. Nor is one whose conversation left the tree it was in.
    pub fn is_lost(&self) -> bool {
        let dir = self.files.dir();
        dir.is_none_or(|dir| self.files.stored().is_err() && !dir.join(REVOKED).exists())
    }

    /// Keeps `dir` as where the main agent works, as the session's start says beyond doubt, and
    /// gives whether later hooks will find it there. A malformed state is replaced by what of it
    /// still reads, so that no event that waits is lost with the rest. Nothing else is kept of a
    /// session in which Yard Client `waits` to be asked.
    pub fn place(&self, dir: &str, waits: bool) -> bool {
        let id = self.id.as_deref();
        let starts = |state: &mut State| state.starts_in(dir, id, waits);
        self.files.update(true, within(STATE_WITHIN), starts);
        self.restore(dir);
        let state = self.read();
        state.dir() == Some(dir) && state.foreground() == id
    }

    /// Takes the state at its word again once it names `dir`, where the main agent said anew that
    /// it works: one that could not be saved names a tree the agent may have left.
    fn restore(&self, dir: &str) {
        if self
            .files
            .stored()
            .is_ok_and(|state| state.dir() == Some(dir))
            && let Some(session) = self.files.dir()
        {
            let _ = remove_if_present(&session.join(REVOKED));
        }
    }

    /// Forgets where the main agent works, and gives whether it is forgotten.
    fn displace(&self) -> bool {
        let forgets = |state: &mut State| state.works_in(None);
        self.files.update(false, within(STATE_WITHIN), forgets).1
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
        let mark = self.files.dir().map(|dir| dir.join(REVOKED));
        match mark.filter(|mark| mark.exists()) {
            Some(mark) => self.lifetime() != Some(Lifetime::Left) || ended(&mark),
            None => self.mark(ended),
        }
    }

    /// Where the main agent of a conversation that ended had worked.
    pub fn ended_in(&self) -> Option<String> {
        let ended = self.is_ended().then(|| self.files.stored().ok())??;
        ended.dir().map(str::to_owned)
    }

    /// Whether the session is marked as ended.
    fn is_ended(&self) -> bool {
        let mark = self.files.dir().map(|dir| fs::read(dir.join(REVOKED)));
        mark.is_some_and(|mark| mark.is_ok_and(|mark| mark == ENDED))
    }

    /// Marks the session as `write` does the file it is given, or else forgets where the main agent
    /// works, and gives whether either was done.
    fn mark(&self, write: impl FnOnce(&Path) -> bool) -> bool {
        let Some(session) = self.files.dir() else {
            return true;
        };
        let placed = self
            .files
            .stored()
            .map_or(true, |state| state.dir().is_some());
        !placed || write(&session.join(REVOKED)) || self.displace()
    }

    /// Records `report` of the main agent in `scene`, by the state as it was `seen` where it can be
    /// neither changed nor saved, and gives why its call is refused, where it is. A prompt that names
    /// the main agent says where it works, as a start does. What the turn it ends `took` is told of ahead
    /// of that end. It is saved and posted by `until`.
    pub fn tell(
        &self,
        (report, took): (Report, Vec<Request>),
        scene: &Scene,
        seen: State,
        (until, port): (Duration, u16),
    ) -> native::Result<Option<String>> {
        let places = report.repairs;
        let turn = report.turn;
        let usage = |state: &mut State| state.take_usage(scene, turn, &took);
        let taken = self.files.record(report, scene, seen, usage, until);
        if places {
            self.restore(scene.dir());
        }
        self.files.finish(taken, scene, until, port)
    }

    /// The events the session has yet to post, as the guards ask an adapter for them.
    pub fn held(&self) -> (Vec<Value>, Vec<Value>) {
        self.files.held()
    }

    /// Posts what waits, in the time a hook has.
    pub fn post(&self) {
        self.files.post(deadline());
    }
}
