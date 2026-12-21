//! The Loft mod's observations, relayed by `loft yard claude hook --observations` (the Claude
//! Yard hook Feature): a batch is read whole, each observation becomes the events the Yard
//! translator makes of it, and those events alone are posted to the verified page server, which
//! the relay reports as done only once the server accepts them. Nothing is posted of a batch any
//! observation of which is refused.
//!
//! The mod sends a batch the server did not take again, with what it observed since. So that it
//! comes to the same events, in the same order, under the same ids and with the same payloads,
//! the events each observation came to are kept in `~/.yard/claude/observed/<session>.json`,
//! with what the translator keeps of the session's observations, for its newest [`KEPT`]
//! observations; a file a day old is removed. Each event takes the observation's id, and the
//! first the session's observations come to after one the mod dropped observations before says
//! how many it dropped. The translator judges no observation: the command hooks judged its calls.

mod batch;

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::store::{OBSERVED, Store};
use crate::yard::hosts::translator::{self, Activity, Observation};
use crate::yard::page::post::{Delivery, deliver};
use batch::Item;

/// The most observations of a session whose events are kept for a batch sent again.
const KEPT: usize = 1024;

/// How long a session's observations are kept after they were last written to.
const DAY: Duration = Duration::from_hours(24);

/// Why a batch is refused where no home is known.
const UNKEPT: &str = "no home directory keeps Yard's files";

/// How long the relay waits for the page server's answer: recording waits on git and Yard Log.
const ANSWER: Duration = Duration::from_secs(30);

/// What the translator keeps of a session's observations.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    activity: Activity,
    /// The events each observation came to, by its id, oldest first.
    translated: Vec<(String, Vec<Value>)>,
    /// The observations dropped before ones that came to no event, which the next event says.
    dropped: u64,
}

impl Kept {
    fn events_of(&self, id: &str) -> Option<&Vec<Value>> {
        let mut kept = self.translated.iter();
        kept.find(|(kept, _)| kept == id).map(|(_, events)| events)
    }
}

/// Reads the batch from `source`, translates it and posts its events to the page server that
/// runs; why it did not, where it did not.
pub fn relay(source: &Path) -> Result<(), String> {
    let value = crate::yard::input::json(source).map_err(super::super::codex::message)?;
    let events = translated(value)?;
    let home = Home::from_env().ok_or(UNKEPT)?;
    if events.is_empty() {
        return Ok(());
    }
    let refused = || "The verified Yard server did not accept the post.".to_owned();
    let port = crate::yard::page::running(&home)
        .ok()
        .flatten()
        .ok_or_else(refused)?
        .port;
    match deliver(&home, port, "/api/events", &json!(events), ANSWER) {
        Delivery::Answered(200, receipt) if accepted(&receipt, events.len()) => Ok(()),
        _ => Err(refused()),
    }
}

/// Whether `receipt`, the page server's answer to a post of `sent` events, says it took every
/// one: it rejected none, and recorded or skipped each, an event it had recorded before counting
/// as recorded. A receipt of any other shape takes nothing.
fn accepted(receipt: &[u8], sent: usize) -> bool {
    let Ok(receipt) = serde_json::from_slice::<Value>(receipt) else {
        return false;
    };
    let count = |field: &str| receipt.get(field).and_then(Value::as_u64);
    let taken = count("recorded").zip(count("skipped"));
    let rejected = receipt.get("rejected").and_then(Value::as_array);
    rejected.is_some_and(Vec::is_empty)
        && taken.and_then(|(recorded, skipped)| recorded.checked_add(skipped))
            == u64::try_from(sent).ok()
}

/// The events the batch `value` comes to, once it is read whole.
pub fn translated(value: Value) -> Result<Vec<Value>, String> {
    let items = batch::read(value)?;
    let store = Store::of_home().ok_or(UNKEPT)?;
    translate(&store, &items)
}

/// The events `items` come to, in their order: those an observation came to before, else those
/// it comes to now, kept for a batch sent again. An observation of a tree that does not use Loft
/// comes to none, and nothing is kept of it.
fn translate(store: &Store, items: &[Item]) -> Result<Vec<Value>, String> {
    let mut sessions: Vec<&str> = Vec::new();
    for item in items {
        if !sessions.contains(&item.session()) {
            sessions.push(item.session());
        }
    }
    let mut out: Vec<Vec<Value>> = vec![Vec::new(); items.len()];
    for session in sessions {
        // Whether each of the session's callers' trees uses Loft, asked once for each caller and
        // directory: a session's stage carries Loft to directories that another's does not.
        let mut using: HashMap<(String, Option<String>), bool> = HashMap::new();
        let mut uses_loft = |item: &Item| {
            *using
                .entry(item.caller())
                .or_insert_with(|| item.uses_loft())
        };
        let path = store.of_session(OBSERVED, session);
        let seen: Kept = Store::peek_at(&path);
        let mine: Vec<(usize, &Item)> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.session() == session)
            .filter(|(_, item)| seen.events_of(item.id()).is_some() || uses_loft(item))
            .collect();
        if mine.is_empty() {
            continue;
        }
        let observations: Vec<(usize, &Item, Observation)> = mine
            .iter()
            .map(|(index, item)| (*index, *item, item.observation()))
            .collect();
        let held = || (Vec::new(), Vec::new());
        let prepared: Vec<_> = observations
            .iter()
            .map(|(index, item, observation)| {
                let fresh = seen.events_of(item.id()).is_none();
                (
                    *index,
                    *item,
                    fresh.then(|| translator::prepare(observation, &seen.activity, &held)),
                )
            })
            .collect();
        let translated = store.change(&path, |kept: &mut Kept| {
            prepared
                .into_iter()
                .map(|(index, item, prepared)| Ok((index, events(kept, item, prepared)?)))
                .collect::<Result<Vec<_>, String>>()
        })??;
        for (index, events) in translated {
            out[index] = events;
        }
        prune(store, &path);
    }
    Ok(out.into_iter().flatten().collect())
}

/// The events `item` comes to in the session's `kept` observations: those kept for it, else
/// what `prepared` translates to, each taking the observation's id, kept for it.
fn events(
    kept: &mut Kept,
    item: &Item,
    prepared: Option<translator::Prepared>,
) -> Result<Vec<Value>, String> {
    let id = item.id();
    if let Some(events) = kept.events_of(id) {
        return Ok(events.clone());
    }
    let Some(prepared) = prepared else {
        return Ok(Vec::new());
    };
    let translated = prepared
        .translate(&mut kept.activity)
        .map_err(super::super::codex::message)?;
    let mut events = translated.events;
    kept.dropped = kept.dropped.saturating_add(item.dropped());
    for (place, event) in events.iter_mut().enumerate() {
        event["eventId"] = json!(if place == 0 {
            id.to_owned()
        } else {
            format!("{id}.{place}")
        });
    }
    if let Some(first) = events.first_mut().filter(|_| kept.dropped > 0) {
        first["dropped"] = json!(kept.dropped);
        kept.dropped = 0;
    }
    kept.translated.push((id.to_owned(), events.clone()));
    let over = kept.translated.len().saturating_sub(KEPT);
    kept.translated.drain(..over);
    Ok(events)
}

/// Removes the observations of each session last written to a day or more before `written`, the
/// file just written: the files are compared by when they were written, which reads no clock.
fn prune(store: &Store, written: &Path) {
    let Ok(newest) = fs::metadata(written).and_then(|meta| meta.modified()) else {
        return;
    };
    let Ok(entries) = fs::read_dir(store.path(OBSERVED)) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| newest.duration_since(modified).ok())
            .is_some_and(|age| age >= DAY);
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::accepted;

    #[test]
    fn only_a_receipt_that_took_every_event_sent_accepts_the_batch() {
        let taken = br#"{"recorded":2,"skipped":1,"rejected":[],"repeated":[1]}"#;
        assert!(accepted(taken, 3));
        for (case, receipt) in [
            (
                "a rejected event",
                &br#"{"recorded":3,"skipped":0,"rejected":[{"index":2}]}"#[..],
            ),
            (
                "fewer events taken",
                br#"{"recorded":2,"skipped":0,"rejected":[]}"#,
            ),
            (
                "more events taken",
                br#"{"recorded":4,"skipped":0,"rejected":[]}"#,
            ),
            ("no rejected list", br#"{"recorded":3,"skipped":0}"#),
            (
                "a rejected object",
                br#"{"recorded":3,"skipped":0,"rejected":{}}"#,
            ),
            ("no skipped count", br#"{"recorded":3,"rejected":[]}"#),
            (
                "a negative count",
                br#"{"recorded":4,"skipped":-1,"rejected":[]}"#,
            ),
            (
                "a count as text",
                br#"{"recorded":"3","skipped":0,"rejected":[]}"#,
            ),
            (
                "counts that overflow",
                br#"{"recorded":18446744073709551615,"skipped":4,"rejected":[]}"#,
            ),
            ("a list", br"[]"),
            ("no JSON", b"recorded"),
            ("nothing", b""),
        ] {
            assert!(!accepted(receipt, 3), "{case}");
        }
    }
}
