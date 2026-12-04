//! A session's token totals as the page server counts them from its events, and the replay of
//! the session's event log on this machine, `~/.yard/events/<session id>.jsonl`, through which
//! the page server rebuilds what a session kept and `loft yard upgrade` counts a session again.

use std::collections::BTreeMap;

use serde_json::Value;
use yardlog::Agent;
use yardlog::session::others::Others;
use yardlog::session::placed::Placed;
use yardlog::session::totals::{Request, Totals, TotalsFormat, Toward};
use yardlog_store::home::Home;

use super::event::Event;
use super::event_ids::{Receipt, Receipts};
use crate::yard::home_json::strings;

/// Counts `event` into `totals` where it is a model request or a compaction, toward what `toward`
/// names; says whether it counted. The host's version, the provider, the other counts and the
/// tools called are taken as the event gives them, where it gives them.
pub fn count(totals: &mut Totals, event: &Event, toward: Toward<'_>) -> bool {
    let compaction = match event.kind.as_str() {
        "request" => false,
        "compaction" => true,
        _ => return false,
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
    totals.apply(&request, toward)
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
    pub tree: &'a str,
    pub branch: &'a str,
    pub stage: Option<&'a str>,
    pub open: &'a [String],
    pub placed: Option<Placed>,
}

impl Logged<'_> {
    /// What the line's event counted toward.
    pub fn toward(&self) -> Toward<'_> {
        Toward {
            stage: self.stage,
            open: self.open,
            placed: self.placed.as_ref(),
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
    for line in bytes.split(|byte| *byte == b'\n') {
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
            tree,
            branch,
            stage: line["stage"].as_str(),
            open: &open,
            placed: line.get("placed").and_then(Placed::read),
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
