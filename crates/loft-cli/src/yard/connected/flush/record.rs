//! `~/.yard/flush.json`: for each address of Yard Server, the last run of the flush that sent to
//! it: when it ended and how, why it failed where it did, the time before which no run makes a
//! request, the runs in a row that made a request and failed, the client of each kept sign-in
//! that was refused, where the address waits for a new one, and the versions marked `later`,
//! each with the code it was put off for, with the time before which they are not sent again. A
//! version is marked so where Yard Server will take it later, or where it did not go alone while
//! another did. Only a run that holds `~/.yard/flush.lock` writes the file, through a temporary
//! one renamed into place; a file that does not read holds no record. It holds no token.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize as _;
use serde_json::{Map, Value, json};
use yardlog::Time;
use yardlog_store::YardStoreError;
use yardlog_store::home::{Home, HomeFile};

use crate::yard::home_json;

/// One address's record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// When the run ended, in seconds since the Unix epoch.
    pub ended: u64,
    pub outcome: String,
    /// Why the run failed, where it did.
    pub why: Option<String>,
    /// The client of each kept sign-in refused in the run, where the address waits for a new
    /// sign-in: none where it waits for none.
    pub refused_clients: Vec<String>,
    /// The time before which no run makes a request, in seconds: the one Yard Server asked for, or
    /// the end of the pause after failed runs.
    pub not_before: Option<u64>,
    /// The versions marked `later`, by key, each with the code it was put off for.
    pub later: BTreeMap<String, String>,
    /// The runs in a row that made a request and failed.
    pub failures: u32,
    /// The time before which the versions marked `later` are not sent again: an hour after a run
    /// last marked one, in seconds.
    pub later_not_before: Option<u64>,
}

/// How long the versions marked `later` are not sent again, in seconds.
const LATER: u64 = 60 * 60;

impl Record {
    /// The time before which no run makes a request, where it has not come by `now`, in seconds
    /// since the Unix epoch.
    #[must_use]
    pub fn paused(&self, now: u64) -> Option<u64> {
        self.not_before.filter(|time| now < *time)
    }

    /// The keys of the versions marked `later`.
    #[must_use]
    pub fn later_keys(self) -> BTreeSet<String> {
        self.later.into_keys().collect()
    }

    /// The keys of the versions marked `later` that are not sent again by `now`.
    #[must_use]
    pub fn deferred(&self, now: u64) -> BTreeSet<String> {
        if self.later_not_before.is_some_and(|time| now < time) {
            self.later.keys().cloned().collect()
        } else {
            BTreeSet::new()
        }
    }
}

/// What a run that replaces its address's record did.
pub struct Run<'a> {
    pub ended: u64,
    pub outcome: &'static str,
    pub why: Option<String>,
    /// The client of each kept sign-in refused, where the address waits for a new one.
    pub refused_clients: Vec<String>,
    pub not_before: Option<u64>,
    /// The versions the run marked `later`, by key, with their codes.
    pub later: &'a BTreeMap<String, String>,
    /// When the run last marked a version `later`.
    pub later_at: Option<u64>,
    /// The runs in a row that made a request and failed, this one included.
    pub failures: u32,
}

/// The records `home` holds that read, by address.
#[must_use]
pub fn read_all(home: &Home) -> BTreeMap<String, Record> {
    let bytes = home.read(HomeFile::Flush).ok().flatten();
    home_json::object(bytes.as_deref())
        .iter()
        .filter_map(|(endpoint, record)| Some((endpoint.clone(), parse(record)?)))
        .collect()
}

/// Replaces `endpoint`'s record with `run`'s, keeping from the record it replaces a time to come
/// back after that has not passed, and the `later` key of each entry `waiting`, the keys of the
/// entries for the address, still holds: the record written. An entry Yard Server stored, held or
/// refused is no longer waiting, and one the run marked again takes its new code.
///
/// # Errors
///
/// `~/.yard/flush.json` cannot be written.
pub fn replace(
    home: &Home,
    endpoint: &str,
    run: &Run<'_>,
    waiting: &BTreeSet<String>,
) -> Result<Record, YardStoreError> {
    let mut written = Record::default();
    home.update(HomeFile::Flush, |held| {
        let mut all = home_json::object(held.as_deref());
        let previous = all.get(endpoint).and_then(parse).unwrap_or_default();
        written = next(&previous, run, waiting);
        all.insert(endpoint.to_owned(), value(&written));
        Some(home_json::ordered(&all))
    })?;
    Ok(written)
}

/// The record that replaces `previous` after `run`.
pub(super) fn next(previous: &Record, run: &Run<'_>, waiting: &BTreeSet<String>) -> Record {
    let kept = previous.not_before.filter(|time| *time > run.ended);
    let later_not_before = if run.later.is_empty() {
        previous.later_not_before.filter(|time| *time > run.ended)
    } else {
        Some(run.later_at.unwrap_or(run.ended).saturating_add(LATER))
    };
    let mut later: BTreeMap<String, String> = previous
        .later
        .iter()
        .filter(|(key, _)| waiting.contains(*key))
        .map(|(key, code)| (key.clone(), code.clone()))
        .collect();
    later.extend(
        run.later
            .iter()
            .map(|(key, code)| (key.clone(), code.clone())),
    );
    Record {
        ended: run.ended,
        outcome: run.outcome.to_owned(),
        why: run.why.clone(),
        refused_clients: run.refused_clients.clone(),
        not_before: run.not_before.max(kept),
        later,
        failures: run.failures,
        later_not_before,
    }
}

fn time(seconds: u64) -> Value {
    Time::from_unix_seconds(seconds).map_or(Value::Null, |time| json!(time.to_string()))
}

fn seconds(value: &Value) -> Option<u64> {
    value.as_str()?.parse::<Time>().ok().map(Time::unix_seconds)
}

fn value(record: &Record) -> Value {
    let later: Map<String, Value> = record
        .later
        .iter()
        .map(|(key, code)| (key.clone(), json!(code)))
        .collect();
    json!({
        "ended": time(record.ended),
        "outcome": record.outcome,
        "why": record.why,
        "refusedClients": record.refused_clients,
        "notBefore": record.not_before.map_or(Value::Null, time),
        "later": later,
        "failures": record.failures,
        "laterNotBefore": record.later_not_before.map_or(Value::Null, time),
    })
}

fn parse(value: &Value) -> Option<Record> {
    Some(Record {
        ended: seconds(value.get("ended")?)?,
        outcome: value.get("outcome")?.as_str()?.to_owned(),
        why: value.get("why").and_then(Value::as_str).map(str::to_owned),
        refused_clients: value
            .get("refusedClients")
            .and_then(|clients| Vec::deserialize(clients).ok())
            .unwrap_or_default(),
        not_before: value.get("notBefore").and_then(seconds),
        later: value
            .get("later")
            .and_then(Value::as_object)
            .map(|later| {
                later
                    .iter()
                    .filter_map(|(key, code)| Some((key.clone(), code.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default(),
        failures: value
            .get("failures")
            .and_then(Value::as_u64)
            .and_then(|failures| u32::try_from(failures).ok())
            .unwrap_or_default(),
        later_not_before: value.get("laterNotBefore").and_then(seconds),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Record, parse, value};

    #[test]
    fn a_record_without_the_refused_clients_or_with_ones_that_do_not_read_names_none() {
        let record = Record {
            outcome: "failed".to_owned(),
            refused_clients: vec!["client-1".to_owned()],
            failures: 2,
            ..Record::default()
        };
        let written = value(&record);
        assert_eq!(parse(&written), Some(record.clone()));
        let none = Record {
            refused_clients: Vec::new(),
            ..record
        };
        let mut earlier = written.clone();
        earlier.as_object_mut().unwrap().remove("refusedClients");
        assert_eq!(parse(&earlier).as_ref(), Some(&none));
        for unread in [json!("client-1"), json!(null), json!(["client-1", 3])] {
            let mut garbled = written.clone();
            garbled["refusedClients"] = unread;
            assert_eq!(parse(&garbled).as_ref(), Some(&none), "{garbled}");
        }
    }
}
