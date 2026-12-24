//! What a provider keeps of a session between its hooks, in a file of the host's own, and its way to
//! the page server. Its host runs a process for each hook and nothing between them, so each hook posts
//! what waits before it ends, within a second. What a hook is answered never hangs on either: a state
//! that cannot be saved and a page server that does not answer leave a refusal standing.

use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use yardlog::actor::identity::is_session_id;
use yardlog_store::home::Home;

use super::deadline::{left, taken, within};
use super::report::{Event, Report};
use super::state::{Keeps, Known, Taken};
use crate::yard::commands::task;
use crate::yard::failure::Failure;
use crate::yard::hosts::receipt::{self, Untaken};
use crate::yard::hosts::translator::{CallIds, Keep, Scene, Started};
use crate::yard::page::{self, post};
use crate::yard::session::adapter_state::{self, LOCK};

/// The longest a hook takes to post what waits.
const POST_WITHIN: Duration = Duration::from_secs(1);

/// The longest a hook takes to save what it came to and then to post what waits. Saving may take all
/// of it, since what is not saved is lost, and what is not posted waits.
const HOOK_WITHIN: Duration = Duration::from_secs(2);

/// The lock under which one hook of the session at a time posts, in the session's directory.
pub(super) const POSTING: &str = "posting.lock";

/// The session id `session` as a name that is no other id's, whatever the file system makes of
/// capitals: in small letters, followed by where its capitals stand, where it has any. No id holds
/// the `~` between the two.
pub(super) fn folded(session: &str) -> String {
    // An id has at most 128 characters.
    let places = session.bytes().rev().fold(0_u128, |places, byte| {
        places << 1 | u128::from(byte.is_ascii_uppercase())
    });
    if places == 0 {
        return session.to_owned();
    }
    format!("{}~{places:x}", session.to_ascii_lowercase())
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

    /// The files of `session` of a host none of whose sessions shares its files with one whose id is
    /// the same but for capitals, also where the file system takes the two for one name.
    pub fn exact(host: &str, session: &str) -> Self {
        let mut files = Self::of(host, session);
        files.dir = files.dir.map(|dir| dir.with_file_name(folded(session)));
        files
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
    /// state as it was `seen` where it can be neither changed nor saved. A call that would act for
    /// another agent is refused before the guards judge it. Two hooks may tell of one call at once: the
    /// first to keep a run of a declared check starts it, and nothing here waits for another hook of the
    /// session for longer than `until`. What the provider learned beside the hook, `first` keeps in the same
    /// change of the state, ahead of what the hook reports: a hook that adds nothing leaves it out.
    ///
    /// # Errors
    ///
    /// The clock cannot be read.
    pub fn record(
        &self,
        mut report: Report,
        scene: &Scene,
        mut seen: S,
        first: impl FnOnce(&mut S),
        until: Duration,
    ) -> Result<Taken, Failure> {
        let ids = scene.provider.call_ids;
        if ids == CallIds::OneCall && seen.kept().is_told(&report, ids) {
            return Ok(Taken::default());
        }
        let refused = report.acts_for_another(scene);
        let known = seen.kept().begun_before(&report, ids);
        if let Some(still) = known.and_then(Known::refusal) {
            // All of it is kept already.
            return Ok(Taken {
                refused: refused.or(Some(still)),
                ended: false,
            });
        }
        // A host may name a turn as it starts and ends alone.
        let under_way = seen.kept().under_way();
        let under_way = under_way.filter(|_| report.event != Event::Prompt);
        let turn = report.turn.or(under_way).map(str::to_owned);
        let observation = report.observed(scene, turn.as_deref(), refused);
        let held = || self.held();
        let keep = |call: &str, runs: &Started| {
            let starts = |state: &mut S| state.kept_mut().starts(call, runs, ids);
            self.update(false, until, starts) == (Some(true), true)
        };
        let keep: Option<Keep> = known.is_none().then_some(&keep);
        let mut first = Some(first);
        let mut prepared = Some(seen.kept().prepare(&observation, &held, keep));
        let mut take = |state: &mut S| {
            let prepared = prepared.take().expect("a hook is recorded once");
            // Before `first` can take this very prompt for one the provider knows.
            let again = report.turn.is_some_and(|turn| state.has_begun(turn));
            let begins = report.event == Event::Prompt && !again;
            first.take().expect("a hook is recorded once")(state);
            state.heard(scene, begins);
            state.kept_mut().take(&report, begins, scene, prepared)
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
