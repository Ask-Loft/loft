//! `loft yard status` (the `loft yard status` Feature): whether the versions agents write leave
//! the machine, and where they do not, why. It reads the outbox, `~/.yard/outbox/dead/`,
//! `~/.yard/flush.json` and what turns connected mode on for the tree it runs in: it makes no
//! request, refreshes no token and writes nothing. Each fact is one line, a lowercase key, a colon
//! and the fact, as `loft status` writes its lines; `--format json` gives the same facts as one
//! document. What a server, a proxy, the tree or the outbox gave is written escaped in a line. It
//! exits 0 whatever it finds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Map, Value, json};
use yardlog::Time;
use yardlog_store::home::Home;
use yardlog_store::outbox::{self, Survey};

use super::flush::addresses;
use super::flush::record::{self, Record};
use super::mode::{self, Mode};
use crate::escaped::Escaped;
use crate::finish::Finished;
use crate::json;
use crate::machine::network;
use crate::out::outln;
use crate::yard::args::StatusArgs;

const SCHEMA: &str = "loft-yard-status/1";
const OUTCOME: &str = "reported";

/// Whether connected mode is on, and where it is not, why.
enum Connected {
    /// Off, with what keeps it off where something is to turn it on.
    Off(Option<String>),
    /// On, sending to the address; whether the network client refuses it.
    On { endpoint: String, refused: bool },
}

/// The entries waiting for one address.
struct Entries {
    count: usize,
    /// Of them, those whose versions the address's record marks `later`.
    later: usize,
    /// Each code they are marked with, as the record holds it.
    codes: BTreeSet<String>,
    /// Whether the two variables or a kept sign-in give a token for the address.
    sendable: bool,
}

/// What waits in the outbox.
struct Waiting {
    for_address: usize,
    other_addresses: usize,
    /// Of the entries for the address, those put off.
    later_for_address: usize,
    /// Of the entries for other addresses, those put off.
    later_elsewhere: usize,
    skipped: usize,
    by_address: BTreeMap<String, Entries>,
}

/// What `loft yard status` reports.
struct Report {
    connected: Connected,
    /// Each of the two variables that is unset or empty, whatever turns connected mode on.
    missing: Vec<&'static str>,
    waiting: Waiting,
    /// The last run for the address, where connected mode is on and one is recorded.
    last: Option<Record>,
    dead: Vec<(String, String)>,
    /// The time now, in seconds since the Unix epoch.
    now: u64,
    /// Whether a home directory is known to keep `~/.yard/` in.
    home_known: bool,
}

pub fn run(args: &StatusArgs) -> Finished {
    let report = report();
    if args.output.json() {
        json::print(&json::result(SCHEMA, OUTCOME, fields(&report), Vec::new()));
    } else {
        for line in lines(&report) {
            outln!("{line}");
        }
    }
    Finished::success(OUTCOME)
}

fn report() -> Report {
    let now = crate::connect::remote::now().unwrap_or_default();
    let home = Home::from_env();
    let records = home.as_ref().map(record::read_all).unwrap_or_default();
    let (connected, last) = match mode::here() {
        Mode::Off(reason) => (Connected::Off(reason.said()), None),
        Mode::On(outbox) => {
            let endpoint = outbox.endpoint().to_owned();
            let last = records.get(&endpoint).cloned();
            let refused = network::allowed(&endpoint).is_none();
            (Connected::On { endpoint, refused }, last)
        }
    };
    let home_known = home.is_some();
    let dir = home.map(|home| home.outbox_dir());
    let survey = dir
        .as_deref()
        .and_then(|dir| outbox::survey(dir).ok())
        .unwrap_or_default();
    let dead = dir.as_deref().map(dead).unwrap_or_default();
    Report {
        waiting: waiting(&connected, &survey, &records),
        connected,
        missing: mode::variables().err().unwrap_or_default(),
        last,
        dead,
        now,
        home_known,
    }
}

/// What waits in the outbox, for the address where connected mode is on and for the others: an
/// entry counts as put off where the record of the address it is for, in `records`, holds its
/// version as `later`.
fn waiting(connected: &Connected, survey: &Survey, records: &BTreeMap<String, Record>) -> Waiting {
    let sendable = addresses::sendable();
    let by_address: BTreeMap<String, Entries> = survey
        .waiting
        .iter()
        .map(|(address, keys)| {
            let codes: Vec<&String> = records.get(address).map_or_else(Vec::new, |record| {
                keys.iter()
                    .filter_map(|key| record.later.get(key))
                    .collect()
            });
            let entries = Entries {
                count: keys.len(),
                later: codes.len(),
                codes: codes.into_iter().cloned().collect(),
                sendable: sendable.contains(address),
            };
            (address.clone(), entries)
        })
        .collect();
    let all: usize = by_address.values().map(|entries| entries.count).sum();
    let all_later: usize = by_address.values().map(|entries| entries.later).sum();
    let (ours, ours_later) = match connected {
        Connected::On { endpoint, .. } => by_address
            .get(endpoint)
            .map_or((0, 0), |entries| (entries.count, entries.later)),
        Connected::Off(_) => (0, 0),
    };
    Waiting {
        for_address: ours,
        other_addresses: all - ours,
        later_for_address: ours_later,
        later_elsewhere: all_later - ours_later,
        skipped: survey.newer,
        by_address,
    }
}

/// The files of `dead/` under `dir`, each with its reason, `unknown` where it has none.
fn dead(dir: &Path) -> Vec<(String, String)> {
    outbox::dead(dir)
        .unwrap_or_default()
        .into_iter()
        .map(|dead| {
            let reason = dead.reason.unwrap_or_else(|| "unknown".to_owned());
            (dead.file, reason)
        })
        .collect()
}

fn time(seconds: u64) -> String {
    Time::from_unix_seconds(seconds).map_or_else(|_| seconds.to_string(), |time| time.to_string())
}

fn lines(report: &Report) -> Vec<String> {
    let mut lines = vec![connected_line(&report.connected)];
    lines.push(waiting_line(&report.connected, &report.waiting));
    if let Connected::On { .. } = report.connected {
        lines.push(last_line(report.last.as_ref(), report.now));
    }
    if report.dead.is_empty() {
        lines.push("dead: none".to_owned());
    } else {
        lines.push(format!("dead: {}", report.dead.len()));
        lines.extend(
            report
                .dead
                .iter()
                .map(|(file, reason)| format!("dead {}: {}", Escaped(file), Escaped(reason))),
        );
    }
    lines
}

fn connected_line(connected: &Connected) -> String {
    match connected {
        Connected::Off(None) => "connected mode: off".to_owned(),
        Connected::Off(Some(why)) => format!("connected mode: off; {why}"),
        Connected::On { endpoint, refused } => {
            let line = format!("connected mode: on, sending to {}", Escaped(endpoint));
            if *refused {
                format!("{line}, which is refused: {}", network::CONTACTED)
            } else {
                line
            }
        }
    }
}

fn waiting_line(connected: &Connected, waiting: &Waiting) -> String {
    let mut parts = Vec::new();
    if let Connected::On { .. } = connected {
        if waiting.for_address > 0 || waiting.other_addresses > 0 {
            parts.push(counted(
                waiting.for_address,
                waiting.later_for_address,
                "this address",
            ));
        }
        if waiting.other_addresses > 0 {
            parts.push(counted(
                waiting.other_addresses,
                waiting.later_elsewhere,
                "other addresses",
            ));
        }
    } else if !waiting.by_address.is_empty() {
        let each: Vec<String> = waiting
            .by_address
            .iter()
            .map(|(address, entries)| {
                counted(entries.count, entries.later, &Escaped(address).to_string())
            })
            .collect();
        parts.push(each.join(", "));
    }
    if waiting.skipped > 0 {
        parts.push(format!("{} of a newer loft", waiting.skipped));
    }
    let codes: BTreeSet<&String> = waiting
        .by_address
        .values()
        .flat_map(|entries| &entries.codes)
        .collect();
    if !codes.is_empty() {
        let codes: Vec<String> = codes
            .into_iter()
            .map(|code| format!("`{}`", Escaped(code)))
            .collect();
        parts.push(format!("later for {}", codes.join(", ")));
    }
    let unsent: Vec<String> = waiting
        .by_address
        .iter()
        .filter(|(_, entries)| !entries.sendable)
        .map(|(address, _)| Escaped(address).to_string())
        .collect();
    if !unsent.is_empty() {
        parts.push(format!("nothing sends those for {}", unsent.join(", ")));
    }
    if parts.is_empty() {
        "waiting: none".to_owned()
    } else {
        format!("waiting: {}", parts.join("; "))
    }
}

/// `count` entries for `whom`, naming the `later` of them put off.
fn counted(count: usize, later: usize, whom: &str) -> String {
    if later > 0 {
        format!("{count} for {whom}, {later} of them later")
    } else {
        format!("{count} for {whom}")
    }
}

fn last_line(last: Option<&Record>, now: u64) -> String {
    let Some(last) = last else {
        return "last attempt: none".to_owned();
    };
    let mut line = format!("last attempt: {} {}", time(last.ended), last.outcome);
    if let Some(why) = &last.why {
        line = format!("{line}: {}", Escaped(why));
    }
    if let Some(after) = last.paused(now) {
        line = format!("{line}; no request before {}", time(after));
    }
    line
}

fn fields(report: &Report) -> Value {
    let mut fields = Map::new();
    let (connected, why, refused) = match &report.connected {
        Connected::Off(why) => (false, why.as_ref(), false),
        Connected::On { endpoint, refused } => {
            fields.insert("endpoint".to_owned(), json!(endpoint));
            (true, None, *refused)
        }
    };
    fields.insert("connected".to_owned(), json!(connected));
    fields.insert("missing".to_owned(), json!(report.missing));
    fields.insert("why".to_owned(), json!(why));
    fields.insert("refused".to_owned(), json!(refused));
    fields.insert("homeKnown".to_owned(), json!(report.home_known));
    let waiting = &report.waiting;
    let by_address: Vec<Value> = waiting
        .by_address
        .iter()
        .map(|(address, entries)| {
            json!({
                "address": address,
                "waiting": entries.count,
                "later": entries.later,
                "codes": entries.codes,
                "sendable": entries.sendable,
            })
        })
        .collect();
    fields.insert(
        "waiting".to_owned(),
        json!({
            "forAddress": waiting.for_address,
            "otherAddresses": waiting.other_addresses,
            "later": waiting.later_for_address + waiting.later_elsewhere,
            "skipped": waiting.skipped,
            "byAddress": by_address,
        }),
    );
    fields.insert(
        "lastAttempt".to_owned(),
        report.last.as_ref().map_or(Value::Null, |last| {
            json!({
                "ended": time(last.ended),
                "outcome": last.outcome,
                "why": last.why,
                "notBefore": last.paused(report.now).map(time),
            })
        }),
    );
    let dead: Vec<Value> = report
        .dead
        .iter()
        .map(|(file, reason)| json!({ "file": file, "reason": reason }))
        .collect();
    fields.insert("dead".to_owned(), json!(dead));
    Value::Object(fields)
}
