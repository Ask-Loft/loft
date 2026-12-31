//! What each session's mod last told, with its beat, of its events that are not recorded, in
//! `~/.yard/unposted.json`: kept until a beat of the session tells of none, so that what a session
//! lost is still told of once it and the page server have ended.

use serde_json::{Value, json};
use yardlog::Time;
use yardlog::actor::identity::SessionKey;
use yardlog_store::home::{Home, HomeFile};

use crate::yard::failure::Failure;
use crate::yard::home_json;
use crate::yard::page::briefing::clipped;

/// The most characters of a reason.
const REASON: usize = 300;

/// A session's events that are not recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unposted {
    pub events: u64,
    /// The model requests among them.
    pub requests: u64,
    /// When the first try to post them failed.
    pub since: Time,
    /// Why the last one did, as one line.
    pub reason: String,
}

impl Unposted {
    /// What `told` tells of events, a beat's account or one that is kept; none where it does not
    /// read or tells of no event.
    fn of(told: &Value) -> Option<Self> {
        let reason = told["reason"].as_str()?.split_whitespace();
        let reason = reason.collect::<Vec<_>>().join(" ");
        Some(Self {
            events: told["events"].as_u64().filter(|events| *events > 0)?,
            requests: told["requests"].as_u64()?,
            since: home_json::time(&told["since"])?,
            reason: clipped(&reason, REASON),
        })
    }

    /// As the file holds what was told at `at`.
    fn kept(&self, at: Time) -> Value {
        json!({
            "events": self.events,
            "requests": self.requests,
            "since": self.since.to_string(),
            "reason": self.reason,
            "at": at.to_string(),
        })
    }
}

/// Keeps what a beat of `session` at `at` tells of its events that are not recorded, and drops
/// what was kept of any session for longer than a session is kept; or drops what is kept of
/// `session` where the beat tells of none. Nothing is written where that changes nothing, so that
/// the file changes only as what it tells does.
pub fn note(home: &Home, session: &str, told: &Value, at: Time) -> Result<(), Failure> {
    let told = Unposted::of(told);
    if told.is_none() && !held(home)?.contains_key(session) {
        return Ok(());
    }
    home_json::update(home, HomeFile::Unposted, None, |bytes| {
        let mut map = home_json::object(bytes.as_deref());
        if let Some(told) = told {
            if map.get(session).and_then(Unposted::of).as_ref() == Some(&told) {
                return None;
            }
            map.retain(|_, kept| home_json::is_within(&kept["at"], home_json::KEPT, at));
            map.insert(session.to_owned(), told.kept(at));
        } else {
            map.remove(session)?;
        }
        Some(home_json::ordered(&map))
    })
}

/// Each session events are kept of that are not recorded, with what its mod last told of them.
pub fn all(home: &Home) -> Result<Vec<(SessionKey, Unposted)>, Failure> {
    let held = held(home)?;
    let each = held
        .iter()
        .filter_map(|(session, kept)| Some((SessionKey::parse(session), Unposted::of(kept)?)));
    Ok(each.collect())
}

/// What the mod of the session whose key is `session` last told of its events that are not
/// recorded, where that is kept.
pub fn last_told(home: &Home, session: &str) -> Result<Option<Unposted>, Failure> {
    Ok(held(home)?.get(session).and_then(Unposted::of))
}

fn held(home: &Home) -> Result<serde_json::Map<String, Value>, Failure> {
    Ok(home_json::object(home.read(HomeFile::Unposted)?.as_deref()))
}
