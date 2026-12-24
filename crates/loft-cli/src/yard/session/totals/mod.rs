//! A session's token totals as the page server counts them from its events, what the session
//! spent before a Yard Log kept its first event, held until one does, and the replay of the
//! session's event log on this machine, `~/.yard/events/<session id>.jsonl`, through which the
//! page server rebuilds what a session kept and `loft yard upgrade` counts a session again.

use std::collections::BTreeMap;

use serde_json::Value;
use yardlog::session::others::Others;
use yardlog::session::placed::Placed;
use yardlog::session::totals::before::Before;
use yardlog::session::totals::{Request, Totals, TotalsFormat, Toward};
use yardlog::{Agent, Delegate};
use yardlog_store::home::Home;

use super::event::{Event, main_event};
use super::event_ids::{Receipt, Receipts};
use crate::yard::home_json::strings;

/// The kind of the line of a session's event log that carries what the session spent before a
/// Yard Log kept its first event, written as that Yard Log keeps it.
pub const BEFORE: &str = "before";

/// Gives `each` `event` as the totals count it, where it is a model request or a compaction. The
/// host's version, the provider, the other counts and the tools called are taken as the event
/// gives them, where it gives them.
fn as_request<T>(event: &Event, each: impl FnOnce(&Request<'_>) -> T) -> Option<T> {
    let compaction = match event.kind.as_str() {
        "request" => false,
        "compaction" => true,
        _ => return None,
    };
    let model = event.model();
    let request = Request {
        host: &event.host,
        host_version: event.posted["hostVersion"].as_str(),
        at: event.at,
        who: &event.who,
        model: &model,
        provider: event.posted["provider"].as_str(),
        compaction,
        tokens: event.tokens(),
        others: Others::read(event.posted.get("others"), event.posted.get("tools")),
    };
    Some(each(&request))
}

/// The number of model requests the mod dropped before `event`, as it says.
pub fn dropped_requests(event: &Event) -> u64 {
    event.posted["droppedRequests"].as_u64().unwrap_or(0)
}

/// Counts `event` into `totals`: a model request or a compaction toward what `toward` names, the
/// line that carries what the session spent before the Yard Log kept its first event apart, and
/// the model requests the mod dropped before it by their number; says whether it counted.
pub fn count(totals: &mut Totals, event: &Event, toward: Toward<'_>) -> bool {
    let dropped = dropped_requests(event);
    let before = (event.kind == BEFORE).then(|| Before::read(&event.posted[BEFORE]));
    totals.set_apart(before.as_ref(), dropped);
    let counted = if before.is_some() {
        true
    } else {
        as_request(event, |request| totals.apply(request, toward)).unwrap_or(false)
    };
    counted || dropped > 0
}

/// What a session spent before a Yard Log kept its first event, held by the page server until one
/// does: its requests' counts, and the model requests the mod dropped meanwhile.
#[derive(Default)]
pub struct Held {
    before: Before,
    dropped: u64,
}

impl Held {
    /// Holds what `event`, which no Yard Log keeps, spent.
    pub fn hold(&mut self, event: &Event) {
        self.dropped = self.dropped.saturating_add(dropped_requests(event));
        as_request(event, |request| self.before.count(request));
    }

    /// Whether nothing is held.
    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.dropped == 0
    }

    /// The line of the session's event log that carries what is held, to be kept in the Yard Log
    /// that keeps `event`, the session's first, before it; none where nothing is held. What is
    /// held is let go.
    pub fn line(&mut self, event: &Event) -> Option<Value> {
        if self.is_empty() {
            return None;
        }
        let held = std::mem::take(self);
        let mut line = main_event(&event.host, &event.session, &event.dir, BEFORE, event.at);
        line[BEFORE] = held.before.json();
        if held.dropped > 0 {
            line["droppedRequests"] = Value::from(held.dropped);
        }
        Some(line)
    }
}

/// Every model the agents of `files`, the totals files of a Yard Log as JSON, ran on, each once
/// and in order; a file of a newer totals format is left out.
pub fn models(files: &[Value]) -> Vec<String> {
    let mut models: Vec<String> = files
        .iter()
        .filter(|file| TotalsFormat::of(file).is_some_and(TotalsFormat::is_known))
        .flat_map(|file| file["agents"].as_array().into_iter().flatten())
        .map(|agent| agent["model"].as_str().unwrap_or("unknown").to_owned())
        .collect();
    models.sort();
    models.dedup();
    models
}

/// One line of a session's event log, as the page server kept it: the event, with the tree and
/// branch of the Yard Log it was kept in, the stage it counted toward, the submissions open and
/// where it lay on an Assembly's line.
pub struct Logged<'a> {
    pub event: Event,
    /// Where the line starts in the log, in bytes.
    pub offset: u64,
    pub tree: &'a str,
    pub branch: &'a str,
    pub stage: Option<&'a str>,
    pub open: &'a [String],
    pub placed: Option<Placed>,
    /// What was known of the launch of the session's main agent, where that is a T3 delegate.
    pub delegate: Option<Delegate>,
}

impl Logged<'_> {
    /// What the line's event counted toward.
    pub fn toward(&self) -> Toward<'_> {
        Toward {
            stage: self.stage,
            open: self.open,
            placed: self.placed.as_ref(),
            delegate: self.delegate.as_ref(),
        }
    }
}

/// Replays session `key`'s event log in the order it was kept, giving `each` line once: a line
/// whose event was kept before, by its receipt, is skipped, as is a line that does not read.
/// Gives the receipts of the events replayed.
pub fn replay(home: &Home, key: &str, mut each: impl FnMut(Logged<'_>)) -> Receipts {
    let mut receipts = Receipts::default();
    let Ok(Some(bytes)) = home.read_events(key) else {
        return receipts;
    };
    let mut next = 0;
    for line in bytes.split(|byte| *byte == b'\n') {
        let offset = next;
        next += line.len() as u64 + 1;
        let Ok(line) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        let (Ok(event), Some(tree), Some(branch)) = (
            Event::read(&line),
            line["tree"].as_str(),
            line["branch"].as_str(),
        ) else {
            continue;
        };
        let Ok(receipt) = Receipt::replay(&line) else {
            continue;
        };
        if receipts.contains(receipt.as_ref()) != Ok(false) {
            continue;
        }
        receipts.keep(receipt.as_ref(), line["stage"].as_str());
        let open = strings(&line["submissions"]);
        each(Logged {
            event,
            offset,
            tree,
            branch,
            stage: line["stage"].as_str(),
            open: &open,
            placed: line.get("placed").and_then(Placed::read),
            delegate: line.get("delegate").and_then(Delegate::read),
        });
    }
    receipts
}

/// The model `agent`'s session's event log last gave for `agent`'s own requests: the model a
/// decision the agent took alone and a resume it recorded name (the Features "Record who took
/// each decision" and "Stop and resume an Assembly").
pub fn last_model(home: &Home, agent: &Agent) -> Option<String> {
    let key = yardlog::actor::identity::session_key(&agent.host, &agent.session);
    let mut model = None;
    replay(home, &key, |logged| {
        if logged.event.agent() == *agent
            && let Some(given) = logged.event.posted["model"].as_str()
        {
            model = Some(given.to_owned());
        }
    });
    model
}

/// Session `key`'s totals in each Yard Log its event log counts toward, by its tree and branch,
/// rebuilt from the log as the page server would count them.
pub fn replayed(home: &Home, key: &str) -> BTreeMap<(String, String), Totals> {
    let mut by_log: BTreeMap<(String, String), Totals> = BTreeMap::new();
    replay(home, key, |logged| {
        let place = (logged.tree.to_owned(), logged.branch.to_owned());
        let totals = by_log
            .entry(place)
            .or_insert_with(|| Totals::new(&logged.event.session));
        count(totals, &logged.event, logged.toward());
    });
    by_log
}

#[cfg(test)]
mod tests;
