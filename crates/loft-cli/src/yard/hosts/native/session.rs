//! What a provider keeps of a session between its hooks, in a file of the host's own, and its way to
//! the page server. Its host runs a process for each hook and nothing between them, so each hook posts
//! what waits before it ends, within a second. What a hook is answered never hangs on either: a state
//! that cannot be saved and a page server that does not answer leave a refusal standing.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::time::Duration;

use loft_ports::lock;
use serde_json::{Value, json};
use yardlog::actor::identity::is_session_id;
use yardlog_store::home::Home;

use super::deadline::{left, taken, within};
use super::report::{Event, Report};
use super::state::{Keeps, Taken};
use crate::yard::commands::task;
use crate::yard::failure::Failure;
use crate::yard::hosts::receipt::{self, Untaken};
use crate::yard::hosts::translator::{CallIds, Scene};
use crate::yard::page::{self, post};
use crate::yard::session::adapter_state::{self, LOCK};

/// The longest a hook takes to post what waits.
const POST_WITHIN: Duration = Duration::from_secs(1);

/// The longest a hook takes to save what it came to and then to post what waits. Saving may take all
/// of it, since what is not saved is lost, and what is not posted waits.
const HOOK_WITHIN: Duration = Duration::from_secs(2);

/// The lock under which one hook of the session at a time posts, in the session's directory.
pub(super) const POSTING: &str = "posting.lock";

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

/// The files of one session of a host, whose state is an `S`.
pub struct Session<S> {
    id: String,
    /// None where the machine has no home or the id is no session's, and nothing can be kept.
    dir: Option<PathBuf>,
    state: PhantomData<S>,
}

impl<S: Keeps> Session<S> {
    pub fn of(host: &str, session: &str) -> Self {
        let home = Home::from_env();
        // An id no session can have would lead to another's files, or out of the home.
        let home = home.filter(|_| is_session_id(session));
        Self::at(
            session,
            home.map(|home| home.dir().join(host).join(session)),
        )
    }

    /// The files of `session` in `dir`.
    pub(super) fn at(session: &str, dir: Option<PathBuf>) -> Self {
        Self {
            id: session.to_owned(),
            dir,
            state: PhantomData,
        }
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The state as it is stored, or an empty one where there is none or it is another session's. It
    /// is replaced whole, so that no lock is needed to look.
    ///
    /// # Errors
    ///
    /// The state cannot be read, or does not read as one.
    pub fn stored(&self) -> Result<S, String> {
        let state: S = self
            .dir()
            .map_or_else(|| Ok(S::default()), adapter_state::read)?;
        Ok(if state.is_of(&self.id) {
            state
        } else {
            S::default()
        })
    }

    /// The state as it is now, or an empty one where there is none to read.
    pub fn read(&self) -> S {
        self.stored().unwrap_or_default()
    }

    /// Changes the state under its lock, had by `until`, and saves it where it changed: gives what
    /// the change came to, none where the state cannot be locked or read, and whether it is saved.
    /// State that does not read as one is left as it is unless the change `repairs` it, which keeps
    /// what of it still reads, so that no event that waits is lost with the rest. Another session's
    /// is left as it is.
    pub fn update<R>(
        &self,
        repairs: bool,
        until: Duration,
        change: impl FnOnce(&mut S) -> R,
    ) -> (Option<R>, bool) {
        let read = |dir: &Path| {
            if repairs {
                adapter_state::recovered(dir)
            } else {
                adapter_state::read(dir).map(|state| (state, true))
            }
        };
        let locked = self.dir().and_then(|dir| {
            let locked = taken(&dir.join(LOCK), until)?;
            let (state, whole): (S, bool) = read(dir).ok()?;
            state.is_of(&self.id).then_some((dir, locked, state, whole))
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

    /// Records `report` of the main agent in `scene` by `until`, and gives what it came to, by the
    /// state as the provider has `seen` it, or as it is read here, where it can be neither changed nor
    /// saved. A call that would act for another agent is refused before the guards judge it.
    ///
    /// # Errors
    ///
    /// The clock cannot be read.
    pub fn record(
        &self,
        mut report: Report,
        scene: &Scene,
        seen: Option<S>,
        until: Duration,
    ) -> Result<Taken, Failure> {
        let starting = report.starts_shell().zip(self.dir());
        let starting =
            starting.and_then(|(call, dir)| lock::lock(&dir.join(starting_lock(call))).ok());
        // Another hook of the very call may have started its runs before this one had the lock.
        let seen = seen.filter(|_| starting.is_none());
        let mut seen = seen.unwrap_or_else(|| self.read());
        let mut refused = report.acts_for_another(scene);
        if scene.provider.call_ids == CallIds::OneCall {
            if seen.kept().is_told(&report) {
                return Ok(Taken::default());
            }
            if report.begins() {
                let recalled = seen.kept().recall(&mut report);
                refused = refused.or(recalled);
            }
        }
        // A host may name a turn as it starts and ends alone.
        let under_way = seen.kept().under_way();
        let under_way = under_way.filter(|_| report.event != Event::Prompt);
        let turn = report.turn.or(under_way).map(str::to_owned);
        let observation = report.observed(scene, turn.as_deref(), refused);
        let held = || self.held();
        let mut prepared = Some(seen.kept().prepare(&observation, &held));
        let mut take = |state: &mut S| {
            let prepared = prepared.take().expect("a hook is recorded once");
            state.heard(scene, state.kept().is_begun_by(&report));
            state.kept_mut().take(&report, scene, prepared)
        };
        let (recorded, _) = self.update(report.repairs, until, &mut take);
        recorded.unwrap_or_else(|| take(&mut seen))
    }

    /// Ends a hook of the main agent in `scene` that came to `taken`: posts what waits by `until`, and
    /// returns the agent's active tasks to open where its work ended. Gives why its call is refused,
    /// where it is.
    ///
    /// # Errors
    ///
    /// The hook could not be taken in.
    pub fn finish(
        &self,
        taken: Result<Taken, Failure>,
        scene: &Scene,
        until: Duration,
        port: u16,
    ) -> super::Result<Option<String>> {
        // No hook may follow the one that ends the work, so its events go first: the release waits for
        // as long as another write holds Yard Log.
        self.post(until);
        if taken.as_ref().is_ok_and(|taken| taken.ended) {
            // Its Yard Logs take it or not, and the hook is answered all the same.
            task::release(&scene.caller(), Path::new(scene.dir()), port);
        }
        Ok(taken.map_err(|_| "the clock cannot be read")?.refused)
    }

    /// The events the session has yet to post, as the guards ask an adapter for them.
    pub fn held(&self) -> (Vec<Value>, Vec<Value>) {
        std::mem::take(self.read().kept_mut()).held()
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
    pub(super) fn post_by(
        &self,
        until: Duration,
        mut deliver: impl FnMut(&[Value], Duration) -> Option<Untaken>,
    ) {
        let Some(dir) = self.dir() else {
            return;
        };
        let Some(_posting) = taken(&dir.join(POSTING), until) else {
            return;
        };
        for _ in 0..2 {
            if left(until).is_zero() {
                return;
            }
            let (batch, saved) = self.update(false, until, |state| state.kept_mut().detach());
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
            let settle = |state: &mut S| state.kept_mut().settle(&untaken);
            let (more, saved) = self.update(false, until, settle);
            if !saved || more != Some(true) || !untaken.again.is_empty() {
                return;
            }
        }
    }
}

/// By when a hook that starts to record now has saved and posted what it will.
pub fn deadline() -> Duration {
    within(HOOK_WITHIN)
}
