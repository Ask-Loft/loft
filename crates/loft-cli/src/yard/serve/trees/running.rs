//! What the list says of a Yard Log by when the sessions that wrote it were last heard: whether one
//! of them runs, when the work ended where none does (its close or its Assembly's earlier merge, its
//! Assembly's pause or the last its sessions were heard), and, of an Assembly at work, that an
//! interruption paused it. An entry is kept until its Yard Log changes, and read by who wrote it,
//! kept with it, at each listing.

use serde_json::{Value, json};
use yardlog::actor::identity::session_key;
use yardlog::assembly::figures::merged_at;
use yardlog::assembly::standing::{Activity, State, last_acted, sessions};
use yardlog::log::Root;
use yardlog::{Time, YardLog};

use crate::yard::home_json::time;
use crate::yard::page::sessions::{Heard, stopped};

/// The states in which no agent works on an Assembly.
const AT_REST: [State; 3] = [State::Paused, State::Shipped, State::Dropped];

/// Who wrote a Yard Log: the sessions of its agents, by their keys, when an agent last did and the
/// person last answered, and when a closed one ended.
#[derive(Clone)]
pub struct Writers {
    sessions: Vec<String>,
    activity: Activity,
    ended: Option<Time>,
}

impl Writers {
    /// Those of the Yard Log whose root is `root`, as the root alone tells them. When the person
    /// last answered is left out: its stages tell that, and only an Assembly's entry, for which
    /// Yard Log is read whole ([`Writers::of_log`]), is read by it.
    pub fn of(root: &Root) -> Self {
        let sessions = sessions(root).into_iter();
        Self {
            sessions: sessions
                .map(|agent| session_key(&agent.host, &agent.session))
                .collect(),
            activity: Activity {
                acted: last_acted(root),
                answered: None,
            },
            ended: ended(root),
        }
    }

    /// Those of Yard Log `log`.
    pub fn of_log(log: &YardLog) -> Self {
        Self {
            activity: Activity::of(log),
            ..Self::of(&log.root)
        }
    }

    /// Says in the list's entry `fields` whether one of them runs at `now`, and where none does
    /// when the work ended.
    pub fn say(&self, fields: &mut Value, heard: &Heard, now: Time) {
        let heard: Vec<Option<Time>> = self.sessions.iter().map(|key| heard.of(key)).collect();
        if let Some(assembly) = fields.get_mut("assembly") {
            self.interrupt(assembly, &heard, now);
        }
        // An agent that writes Yard Log is heard by that change.
        let last = (heard.iter().flatten().copied())
            .chain(self.activity.acted)
            .max();
        let is_running = !stopped(last, now) && !is_at_rest(fields);
        fields["running"] = json!(is_running);
        if is_running {
            return;
        }
        let ended = (self.ended).or_else(|| time(&fields["assembly"]["since"]));
        if let Some(ended) = ended.or(last) {
            fields["lastAt"] = json!(ended.to_string());
        }
    }

    /// The Assembly of an entry paused by an interruption, where it is at work and all of its
    /// agents, last heard at `heard`, went unheard ([`Activity::interruption`]).
    fn interrupt(&self, assembly: &mut Value, heard: &[Option<Time>], now: Time) {
        if assembly["state"] != State::AtWork.as_str() {
            return;
        }
        if let Some(since) = self.activity.interruption(heard, now) {
            assembly["state"] = json!(State::Paused.as_str());
            assembly["pausedBy"] = json!("interruption");
            assembly["since"] = json!(since.to_string());
        }
    }
}

/// When the work in the closed Yard Log whose root is `root` ended: at its close, or at the merge
/// its Assembly records where that came first, since the command that recorded the merge closed
/// it, however much later that ran.
fn ended(root: &Root) -> Option<Time> {
    let closed = root.closed.as_ref()?.at;
    let merged = root.assembly.as_deref().and_then(merged_at);
    Some(merged.map_or(closed, |merged| merged.min(closed)))
}

/// Whether the Yard Log of the entry `fields` takes no work: it is closed, or the Assembly it
/// holds is in one of the states [`AT_REST`].
fn is_at_rest(fields: &Value) -> bool {
    fields["closed"] == true
        || (AT_REST.iter()).any(|state| fields["assembly"]["state"] == state.as_str())
}
