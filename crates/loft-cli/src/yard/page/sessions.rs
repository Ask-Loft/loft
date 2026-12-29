//! When each session was last heard, in `~/.yard/sessions.json`: a session is heard each time
//! the page server hears from its adapter, on the adapter's beat or with an event it posts, when
//! its adapter joins the page server as `loft yard serve` does, and when a leased `loft yard wait
//! --heartbeat` ends pending; no other command records it. A session not heard for 60 seconds has
//! stopped, and the submissions it sent may be taken up.

use std::time::Duration;

use serde_json::{Map, Value, json};
use yardlog::actor::identity::session_key;
use yardlog::assembly::standing::{self, Standing, standing};
use yardlog::{Agent, Time, YardLog};
use yardlog_store::home::{Home, HomeFile};

use crate::yard::failure::Failure;
use crate::yard::home_json;

/// How long a session goes unheard before it counts as stopped: as long as every agent of an
/// Assembly goes unheard before it reads as interrupted.
pub const STOPPED_AFTER: Duration = Duration::from_secs(yardlog::assembly::standing::UNHEARD);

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
    let at = || Ok(json!(at()?.to_string()));
    home_json::set_before(home, HomeFile::Sessions, session, deadline, at)?;
    Ok(())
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

/// When the last of the agents whose Acts `log` holds was last heard on this machine; none where
/// none of them ever was, or the machine's records do not read.
pub fn last_agent_heard(log: &YardLog) -> Option<Time> {
    let home = Home::from_env()?;
    let agents = standing::sessions(&log.root);
    heard_of(&home, agents.into_iter())
        .into_iter()
        .flatten()
        .max()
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
    last.is_none_or(|last| {
        now.unix_seconds().saturating_sub(last.unix_seconds()) >= STOPPED_AFTER.as_secs()
    })
}
