//! The events the mod posts. Each is kept, where an open Yard Log keeps it (its agent's working
//! tree's, else the one that kept its agent's last event, else its main agent's, else, for a T3
//! delegate, its launcher's), in the
//! session's event log on this machine, `~/.yard/events/<session id>.jsonl`, with the tree and
//! branch of that Yard Log, the stage it counts toward and the submissions open; and what it
//! starts or ends, or counts, is kept in the session's activity, token totals and consultation in
//! that Yard Log's folder. The page server rebuilds a session's files, and the state its
//! consultation estimate needs, from its event log the first time it hears of the session. A
//! totals file of a newer totals format, or a consultation file of another format, is left as it
//! is, and the session's events are counted into no file of it.
//!
//! What a session spends before any Yard Log keeps one of its events is held in memory, and
//! counted apart in the first Yard Log that keeps one, through a line of the event log of its own
//! written before that event's. A request no Yard Log keeps leaves its agent's next request with
//! no earlier one to be measured against; a page server that rebuilds the session from its event
//! log does not know of such a request, which the log never held.

pub mod activity;
mod arrival;
pub mod consulted;
mod launched;
pub mod newest;
mod steps;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use yardlog::session::adapter::Descriptor;
use yardlog_store::YardStore;
use yardlog_store::home::Home;
use yardlog_store::session::SessionFile;

use yardlog::session::consult::{Consultation, Live};
use yardlog::session::totals::{Totals, Toward};

use super::http::Response;
use crate::yard::session::event::{Event, Who};
use crate::yard::session::event_ids::Receipts;
use crate::yard::session::totals::{BEFORE, Held};
use crate::yard::session::{session_files, totals};
use activity::Activity;
use arrival::{Arrival, Finding, Lasts, Launchers, LogAt, arrivals, open_at, open_on, working_dir};
use launched::Links;
use newest::Newest;
use steps::{Asked, Steps, Told};

/// What one session keeps in one branch's Yard Log.
#[derive(Default)]
struct Kept {
    activity: Option<Activity>,
    activity_written: bool,
    totals: Option<Totals>,
    consultation: Option<Consultation>,
}

/// What one session keeps, by the tree and branch of each Yard Log it keeps it in. Boxed: a
/// map's leaf holds eleven slots, mostly empty for the one Yard Log a session usually keeps in.
type ByLog = BTreeMap<(String, String), Box<Kept>>;

#[derive(Default)]
struct SessionKept {
    logs: ByLog,
    receipts: Receipts,
    /// The last descriptor the session posted, which each event that carries none is kept under.
    adapter: Option<Descriptor>,
    /// What the session's consultation estimate needs between its events, whichever Yard Log
    /// keeps them.
    live: Live,
    /// The Yard Log that kept each agent's last event.
    last: HashMap<Who, LogAt>,
    /// What the session spent before any Yard Log kept one of its events.
    held: Held,
    /// What its agents did for each task of an Assembly, whichever Yard Log keeps their events.
    steps: Steps,
}

impl SessionKept {
    /// Takes the descriptor `event` carries, if any, as the session's last.
    fn describe(&mut self, event: &Event) {
        if let Some(adapter) = &event.adapter {
            self.adapter = Some(adapter.clone());
        }
    }

    /// Notes that the Yard Log `at` kept `event`, as its agent's last; the line that carries what
    /// the session spent before is no agent's event.
    fn kept_at(&mut self, event: &Event, at: &LogAt) {
        if event.kind != BEFORE {
            self.last.insert(event.who.clone(), at.clone());
        }
    }
}

/// What each session keeps, by session, and the newest text written of each of its files.
#[derive(Default)]
pub struct Sessions {
    kept: Mutex<HashMap<String, SessionKept>>,
    written: Newest,
}

impl Kept {
    /// Keeps what `event` adds, under its session's last descriptor `adapter` and with its
    /// session's estimate state `live`; gives the files whose text changed. Their text is left to
    /// [`Kept::texts`], so that a replay renders none.
    fn apply(
        &mut self,
        event: &Event,
        toward: Toward<'_>,
        adapter: Option<&Descriptor>,
        live: &mut Live,
    ) -> Vec<SessionFile> {
        let stage = toward.stage;
        let mut changed = Vec::new();
        let totals = self
            .totals
            .get_or_insert_with(|| Totals::new(&event.session));
        if totals::count(totals, event, toward) {
            changed.push(SessionFile::Tokens);
        }
        // What the session spent before is counted, and is no event of its activity or
        // consultation.
        if event.kind == BEFORE {
            return changed;
        }
        let activity = self
            .activity
            .get_or_insert_with(|| Activity::new(&event.session));
        if activity.apply(event, stage, adapter) {
            self.activity_written = true;
            changed.push(SessionFile::Activity);
        }
        let consultation = self
            .consultation
            .get_or_insert_with(|| Consultation::new(&event.session, &event.host));
        if consulted::count(consultation, live, event, stage, adapter) {
            changed.push(SessionFile::Consultation);
        }
        changed
    }

    /// The text of each of `files` that is written.
    fn texts(&self, files: impl IntoIterator<Item = SessionFile>) -> Vec<(SessionFile, String)> {
        let text = |file| match file {
            SessionFile::Activity => self
                .activity
                .as_ref()
                .filter(|_| self.activity_written)
                .map(Activity::text),
            SessionFile::Tokens => self
                .totals
                .as_ref()
                .filter(|totals| totals.counted())
                .map(Totals::text),
            SessionFile::Consultation => self
                .consultation
                .as_ref()
                .filter(|consultation| consultation.counted())
                .map(Consultation::text),
        };
        files
            .into_iter()
            .filter_map(|file| Some((file, text(file)?)))
            .collect()
    }
}

/// What a session kept before the page server heard of it, rebuilt from its event log.
fn replay(home: &Home, session: &str) -> SessionKept {
    let mut kept = SessionKept::default();
    kept.receipts = totals::replay(home, session, |logged| {
        kept.describe(&logged.event);
        let at = (logged.tree.to_owned(), logged.branch.to_owned());
        kept.kept_at(&logged.event, &at);
        kept.steps.take(&logged.event, logged.toward().task());
        kept.logs.entry(at).or_default().apply(
            &logged.event,
            logged.toward(),
            kept.adapter.as_ref(),
            &mut kept.live,
        );
    });
    kept
}

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, SessionKept>> {
        let kept = self.kept.lock();
        kept.unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Records the events `body` holds, one event or a list of them in the order they happened.
    pub fn record(&self, home: &Home, body: &[u8]) -> Response {
        match serde_json::from_slice::<Value>(body) {
            Ok(Value::Array(events)) => self.record_events(home, &events),
            Ok(event @ Value::Object(_)) => self.record_events(home, &[event]),
            _ => Response::refused(
                400,
                "input",
                "the request's body is no event or list of events",
            ),
        }
    }

    /// Records `posted`, events in the order they happened. The answer gives how many it
    /// recorded and skipped, the index of each it rejected and why, the index of each it had
    /// recorded before, by its event id, which it counts as recorded and keeps once, the index
    /// of each recorded event whose session file it could not write, and why, and the stage each
    /// recorded event counted toward, by its key, or none.
    pub fn record_events(&self, home: &Home, posted: &[Value]) -> Response {
        let mut recorded = 0;
        let mut skipped = 0;
        let mut rejected = Vec::new();
        let mut repeated = Vec::new();
        let mut unwritten = Vec::new();
        let mut stages = Vec::new();
        let mut read = Vec::new();
        for (index, posted) in posted.iter().enumerate() {
            match Event::read(posted) {
                Ok(event) => read.push((index, event)),
                Err(message) => rejected.push(json!({ "index": index, "message": message })),
            }
        }
        let (indices, events): (Vec<usize>, Vec<Event>) = read.into_iter().unzip();
        hints::hear(home, &events);
        hints::note_main_dirs(home, &events);
        // git and Yard Log are read before the sessions are locked, so that one session's batch
        // does not hold another's posts while it reads them.
        let launchers = Links::of(home).launchers(&events);
        let finding = Finding {
            working: |event: &Event| working_dir(home, event),
            open: open_at,
            open_on,
            lasts: self.lasts(home, &events, &launchers),
            launchers,
        };
        let arrived = arrivals(&events, finding);
        // Each session's file a batch changes is written once, as the batch leaves it.
        let mut changed: BTreeMap<PathBuf, Changed> = BTreeMap::new();
        let mut kept = self.lock();
        for ((index, event), arrival) in indices.into_iter().zip(&events).zip(arrived) {
            let Some(arrival) = arrival else {
                skipped += 1;
                hold(home, &mut kept, event);
                continue;
            };
            match keep(home, &mut kept, event, &arrival) {
                Ok(Keeping {
                    before,
                    stage,
                    files,
                }) => {
                    recorded += 1;
                    repeated.extend(before.then_some(index));
                    stages.push(json!({ "index": index, "stage": stage }));
                    let generation = self.written.generation();
                    note(&mut changed, (index, generation), event, &arrival, files);
                }
                Err(message) => rejected.push(json!({ "index": index, "message": message })),
            }
        }
        // The sessions are let go before the files are written, so that no post waits on a disk;
        // a post that writes after a later one leaves that one's newer text in place.
        drop(kept);
        for (path, ((index, generation), store, file, session, text)) in changed {
            if session_files::foreign(&store, file, &session) {
                continue;
            }
            let wrote = self.written.write(&path, generation, || {
                store.write_session(file, &session, text.as_bytes())
            });
            // The event is kept in its log all the same, and counts when the file is next written.
            if let Err(error) = wrote {
                unwritten.push(json!({ "index": index, "message": error.to_string() }));
            }
        }
        Response::json(
            200,
            &json!({
                "recorded": recorded,
                "skipped": skipped,
                "rejected": rejected,
                "repeated": repeated,
                "unwritten": unwritten,
                "stages": stages,
            }),
        )
    }

    /// The steps of each task of the Assembly `log`, a Yard Log with its token sums as the page
    /// reads it, from the event logs of its sessions on this machine; a session that ran on
    /// another has none here.
    pub fn steps(&self, home: &Home, log: &Value) -> Value {
        let asked = Asked::of(log);
        let mut told = Told::default();
        let mut kept = self.lock();
        for (host, session) in asked.sessions() {
            let key = yardlog::actor::identity::session_key(host, session);
            if home.events(&key).is_file() {
                let steps = &loaded(&mut kept, home, &key).steps;
                told.add(steps, (host, session), &asked);
            }
        }
        told.json()
    }

    /// The Yard Log that kept each agent's last event, for each session `events` names and each of
    /// its `launchers`', as the batch arrives.
    fn lasts(&self, home: &Home, events: &[Event], launchers: &Launchers) -> Lasts {
        let mut kept = self.lock();
        let mut lasts = Lasts::new();
        let mut asked = std::collections::HashSet::new();
        let up = launchers.values().flatten().map(|(session, _)| session);
        for key in events.iter().map(Event::session_key).chain(up.cloned()) {
            if !asked.insert(key.clone()) {
                continue;
            }
            for (who, at) in &loaded(&mut kept, home, &key).last {
                lasts.insert((key.clone(), who.clone()), at.clone());
            }
        }
        lasts
    }
}

/// A session's file a batch changed: the index of the event that last changed it with the
/// number of its text, the store of its Yard Log, which file, whose, and its text.
type Changed = ((usize, u64), YardStore, SessionFile, String, String);

/// Notes the session's files `event` changed, each to be written once the batch is kept.
fn note(
    changed: &mut BTreeMap<PathBuf, Changed>,
    index: (usize, u64),
    event: &Event,
    arrival: &Arrival,
    files: Vec<(SessionFile, String)>,
) {
    for (file, text) in files {
        let path = arrival.store.live_session_path(file, &event.session_key());
        let entry = (
            index,
            arrival.store.clone(),
            file,
            event.session_key(),
            text,
        );
        changed.insert(path, entry);
    }
}

/// Notes `event`, which no Yard Log keeps. Where it is a request, its agent's next request has no
/// earlier one to be measured against; and where no Yard Log has kept an event of its session yet,
/// what it spent is held, once for its event id, for the first Yard Log that keeps one.
fn hold(home: &Home, kept: &mut HashMap<String, SessionKept>, event: &Event) {
    let session = loaded(kept, home, &event.session_key());
    if event.kind == "request" {
        session.live.skipped(&event.who);
    }
    if !session.logs.is_empty() || session.receipts.contains(event.receipt.as_ref()) != Ok(false) {
        return;
    }
    session.receipts.keep(event.receipt.as_ref(), None);
    session.held.hold(event);
}

/// How many sessions the page server keeps in memory; a session it lets go is rebuilt from its
/// event log the next time it is heard of.
const SESSIONS_KEPT: usize = 256;

/// Session `key` as the page server keeps it, rebuilt from its event log where it is not kept in
/// memory; another session is let go where as many as it keeps are kept.
fn loaded<'a>(
    kept: &'a mut HashMap<String, SessionKept>,
    home: &Home,
    key: &str,
) -> &'a mut SessionKept {
    if !kept.contains_key(key) && kept.len() >= SESSIONS_KEPT {
        let gone = kept.keys().next().cloned();
        gone.map(|gone| kept.remove(&gone));
    }
    kept.entry(key.to_owned())
        .or_insert_with(|| replay(home, key))
}

/// What keeping an event did: whether its event id was recorded before, the stage it counted
/// toward, by its key, then or now, and the session's files of its Yard Log's folder whose text
/// changed.
struct Keeping {
    before: bool,
    stage: Option<String>,
    files: Vec<(SessionFile, String)>,
}

/// Appends `event` to its session's log and keeps what it adds.
fn keep(
    home: &Home,
    kept: &mut HashMap<String, SessionKept>,
    event: &Event,
    arrival: &Arrival,
) -> Result<Keeping, String> {
    let tree = arrival.store.tree().display().to_string();
    let branch = arrival.store.branch().to_owned();
    let session = loaded(kept, home, &event.session_key());
    let place_key = (tree.clone(), branch.clone());
    if session.receipts.contains(event.receipt.as_ref())? {
        let files = session
            .logs
            .get(&place_key)
            .map_or_else(Vec::new, |kept| kept.texts(SessionFile::ALL));
        let stage = session.receipts.stage(event.receipt.as_ref());
        return Ok(Keeping {
            before: true,
            stage: stage.map(ToOwned::to_owned),
            files,
        });
    }
    let mut changed = Vec::new();
    // What the session spent before any Yard Log kept one of its events is kept first, apart.
    if let Some(mut line) = session.held.line(event) {
        line["tree"] = json!(tree);
        line["branch"] = json!(branch);
        append(home, event, &line)?;
        let spent = Event::read(&line)?;
        let kept = session.logs.entry(place_key.clone()).or_default();
        let toward = Toward::default();
        changed = kept.apply(&spent, toward, None, &mut session.live);
    }
    let mut line = event.posted.clone();
    if let Some(receipt) = &event.receipt {
        receipt.annotate(&mut line);
    }
    line["tree"] = json!(tree);
    line["branch"] = json!(branch);
    line["stage"] = json!(arrival.stage);
    line["submissions"] = json!(arrival.open);
    if let Some(placed) = &arrival.placed {
        line["placed"] = placed.json();
    }
    append(home, event, &line)?;
    session
        .receipts
        .keep(event.receipt.as_ref(), arrival.stage.as_deref());
    session.describe(event);
    session.kept_at(event, &place_key);
    session.steps.take(event, arrival.toward().task());
    let kept = session.logs.entry(place_key).or_default();
    let more = kept.apply(
        event,
        arrival.toward(),
        session.adapter.as_ref(),
        &mut session.live,
    );
    for file in more {
        if !changed.contains(&file) {
            changed.push(file);
        }
    }
    Ok(Keeping {
        before: false,
        stage: arrival.stage.clone(),
        files: kept.texts(changed),
    })
}

/// Appends `line` to the event log of `event`'s session.
fn append(home: &Home, event: &Event, line: &Value) -> Result<(), String> {
    let text = serde_json::to_vec(line).map_err(|error| error.to_string())?;
    home.append_event(&event.session_key(), &text)
        .map_err(|error| error.to_string())
}

mod hints;

#[cfg(test)]
mod tests;
