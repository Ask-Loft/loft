//! When each session was last heard, in `~/.yard/sessions.json`: a session is heard each time
//! the page server hears from its adapter, on the adapter's beat or with an event it posts, when
//! its adapter joins the page server as `loft yard serve` does, and when a leased `loft yard wait
//! --heartbeat` ends pending; no other command records it. A session not heard for 60 seconds has
//! stopped, and the submissions it sent may be taken up. Where it is heard again, how long it went
//! unheard is kept in `~/.yard/unheard.json`: the record of an Assembly's merge, made after agents
//! were heard again, asks when they had last been heard by the merge.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{Map, Value, json};
use yardlog::actor::identity::session_key;
use yardlog::assembly::heard;
use yardlog::assembly::standing::{self, Standing, standing};
use yardlog::{Agent, Time, YardLog};
use yardlog_store::home::{Home, HomeFile};

use crate::yard::failure::Failure;
use crate::yard::home_json;

/// How long a session goes unheard before it counts as stopped: as long as every agent of an
/// Assembly goes unheard before it reads as interrupted.
pub const STOPPED_AFTER: Duration = Duration::from_secs(yardlog::assembly::standing::UNHEARD);

/// How many of the stretches for which a session went unheard are kept: its latest.
const SILENCES: usize = 50;

/// A stretch for which a session went unheard: when it was last heard before, and when it was heard
/// again.
type Silence = (Time, Time);

/// Records that `session` was heard at `at`.
pub fn heard(
    home: &Home,
    session: &str,
    at: Time,
    deadline: Option<Duration>,
) -> Result<(), Failure> {
    heard_if(home, session, deadline, || Ok(at))
}

/// Records that `session` was heard when `at` says, asked once the lock on the times is had: where it
/// gives an error instead, nothing is recorded.
pub fn heard_if(
    home: &Home,
    session: &str,
    deadline: Option<Duration>,
    at: impl FnOnce() -> Result<Time, Failure>,
) -> Result<(), Failure> {
    let at = |last: Option<&Value>| {
        let at = at()?;
        // Kept before the new time, which would hide that the session went unheard. Only the pause
        // that a merge ends is read from it: one that cannot be kept stops no session, which would
        // read as stopped were it not recorded as heard.
        if let Some(last) = last.and_then(home_json::time)
            && stopped(Some(last), at)
        {
            let _ = keep_silence(home, session, (last, at));
        }
        Ok(json!(at.to_string()))
    };
    home_json::set_before(home, HomeFile::Sessions, session, deadline, at)?;
    Ok(())
}

/// Keeps `silence` of `session` in `home`, whose lock the caller holds, in place of one that starts
/// as it does, which a command kept that did not come to record the session as heard; and drops
/// each silence that ended longer ago than [`home_json::KEPT`].
fn keep_silence(home: &Home, session: &str, silence: Silence) -> Result<(), Failure> {
    let mut kept = silences(home)?;
    let own = kept.entry(session.to_owned()).or_default();
    own.retain(|(since, _)| *since != silence.0);
    own.push(silence);
    own.drain(..own.len().saturating_sub(SILENCES));
    let oldest = silence.1.unix_seconds().saturating_sub(home_json::KEPT);
    let written = |(since, until): Silence| {
        let [since, until] = [since, until].map(|at| at.to_string());
        json!({ "since": since, "until": until })
    };
    let kept: Map<String, Value> = (kept.into_iter())
        .filter_map(|(session, silences)| {
            let silences: Vec<Value> = (silences.into_iter())
                .filter(|(_, until)| until.unix_seconds() >= oldest)
                .map(written)
                .collect();
            (!silences.is_empty()).then_some((session, Value::Array(silences)))
        })
        .collect();
    Ok(home.write(HomeFile::Unheard, &home_json::ordered(&kept))?)
}

/// The silences of each session that `home` keeps, in the order they were kept; one that does not
/// read is left out.
fn silences(home: &Home) -> Result<BTreeMap<String, Vec<Silence>>, Failure> {
    let map = home_json::object(home.read(HomeFile::Unheard)?.as_deref());
    let read = |silence: &Value| {
        let time = |name: &str| home_json::time(&silence[name]);
        Some((time("since")?, time("until")?))
    };
    Ok(map
        .into_iter()
        .map(|(session, kept)| {
            let kept = kept.as_array().into_iter().flatten();
            (session, kept.filter_map(read).collect())
        })
        .collect())
}

/// When `session` was last heard, where it ever was.
pub fn last_heard(home: &Home, session: &str) -> Result<Option<Time>, Failure> {
    let map = home_json::object(home.read(HomeFile::Sessions)?.as_deref());
    Ok(Heard(map).of(session))
}

/// Where the Assembly whose Yard Log is `log` stands, read with when each of its agents'
/// sessions was last heard on this machine: paused by an interruption where it is at work and all
/// of them went unheard; as it stands where the machine's records or the clock do not read.
/// `on_base` says whether its base branch holds its Yard Log.
pub fn standing_heard(log: &YardLog, on_base: bool) -> Option<Standing<'_>> {
    let standing = standing(log, on_base)?;
    let (Some(home), Ok(now)) = (Home::from_env(), crate::yard::now()) else {
        return Some(standing);
    };
    let heard = heard_of(&home, standing.sessions.iter().copied());
    Some(standing.heard(&heard, now))
}

/// When each of the agents whose Acts `log` holds was heard on this machine; one never heard is left
/// out, and all of them are where the machine's records do not read.
pub fn agents_heard(log: &YardLog) -> heard::Sessions {
    let Some(home) = Home::from_env() else {
        return heard::Sessions::new();
    };
    // A silence is kept before the time that ends it, so none is missing from what is read after.
    let last = Heard::read(&home);
    let mut silences = silences(&home).unwrap_or_default();
    let agents = standing::sessions(&log.root).into_iter();
    agents
        .filter_map(|agent| {
            let session = session_key(&agent.host, &agent.session);
            let kept = silences.remove(&session).unwrap_or_default().into_iter();
            let kept = kept.map(|(since, until)| (since, Some(until)));
            let since_last = (last.of(&session)?, None);
            Some((session, std::iter::once(since_last).chain(kept).collect()))
        })
        .collect()
}

/// When each of `agents`' sessions was last heard; none for one never heard, or whose record does
/// not read.
pub fn heard_of<'a>(home: &Home, agents: impl Iterator<Item = &'a Agent>) -> Vec<Option<Time>> {
    Heard::read(home).agents(agents)
}

/// When each session was last heard on this machine, read once for the lookups of one request.
pub struct Heard(Map<String, Value>);

impl Heard {
    /// As `home` keeps it; no session heard where its record does not read.
    pub fn read(home: &Home) -> Self {
        let bytes = home.read(HomeFile::Sessions).ok().flatten();
        Self(home_json::object(bytes.as_deref()))
    }

    /// When the session whose key is `session` was last heard, where it ever was.
    pub fn of(&self, session: &str) -> Option<Time> {
        self.0.get(session).and_then(home_json::time)
    }

    /// The key of each session that has not stopped by `now`, in their order.
    pub fn running(&self, now: Time) -> impl Iterator<Item = &str> {
        (self.0.keys().map(String::as_str)).filter(move |session| !stopped(self.of(session), now))
    }

    /// When each of `agents`' sessions was last heard.
    pub fn agents<'a>(&self, agents: impl Iterator<Item = &'a Agent>) -> Vec<Option<Time>> {
        agents
            .map(|agent| self.of(&session_key(&agent.host, &agent.session)))
            .collect()
    }
}

/// Whether `session`, last heard at `last`, has stopped by `now`: it was never heard, or not
/// for [`STOPPED_AFTER`].
pub fn stopped(last: Option<Time>, now: Time) -> bool {
    last.is_none_or(|last| standing::is_unheard(last, now))
}
