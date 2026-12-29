//! An Assembly's figures as a read gives them (the Features "Count an Assembly's cycles" and
//! "Record who took each decision"): each cycle's time at work, waiting on the person and paused,
//! in seconds, its revisions, its people and its decisions by who took them; and for the
//! Assembly, its cycles, revisions and decisions for each station and in all, its returns, each
//! with the station it went to, and how its approved spec diff grew.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use yardlog::YardLog;
use yardlog::assembly::figures::{Decided, Figures, figures, last_change};
use yardlog::assembly::standing::{Standing, State};
use yardlog::record::assembly::{Assembly, Ending};

/// Adds its figures to each of `cycles`, the cycles of the Assembly whose Yard Log is `log` as the
/// read renders them, read now, and gives the Assembly's; none where the clock does not read.
/// `standing` is where the read finds it stands: a shipped Assembly whose merge is not recorded
/// counts its last cycle to the last change its Yard Log holds, and one that reads as interrupted
/// counts the interruption as paused.
pub fn onto(log: &YardLog, standing: &Standing<'_>, cycles: &mut [Value]) -> Option<Value> {
    let section = log.assembly()?;
    let mut now = crate::yard::now().ok()?;
    if standing.state == State::Shipped && section.merged.is_none() {
        now = now.min(last_change(log));
    }
    let figured = figures(log, now, standing.interrupted);
    let mut own: BTreeMap<String, Map<String, Value>> = (figured.iter())
        .map(|figures| (figures.cycle.key.to_string(), cycle(figures)))
        .collect();
    for rendered in cycles.iter_mut() {
        let found = rendered["key"].as_str().and_then(|key| own.remove(key));
        if let (Some(found), Value::Object(fields)) = (found, rendered) {
            fields.extend(found);
        }
    }
    Some(assembly(log, section, &figured))
}

fn decided(decided: Decided) -> Value {
    json!({ "person": decided.person, "agent": decided.agent })
}

/// Two counts of decisions together.
const fn add(left: Decided, right: Decided) -> Decided {
    Decided {
        person: left.person + right.person,
        agent: left.agent + right.agent,
    }
}

fn cycle(figures: &Figures<'_>) -> Map<String, Value> {
    let people: Vec<Value> = (figures.people.iter())
        .map(|(name, email)| json!({ "name": name, "email": email }))
        .collect();
    let mut fields = Map::new();
    fields.insert("atWork".to_owned(), json!(figures.at_work));
    fields.insert("waiting".to_owned(), json!(figures.waiting));
    fields.insert("paused".to_owned(), json!(figures.paused));
    fields.insert("revisions".to_owned(), json!(figures.revisions));
    fields.insert("people".to_owned(), Value::Array(people));
    fields.insert("decisions".to_owned(), decided(figures.decisions));
    fields
}

/// The Assembly's figures: for each station of its line, in order, its cycles, revisions and
/// decisions; the same in all; each cycle that ended as sent back, with the station it went to;
/// and each spec diff the person approved.
fn assembly(log: &YardLog, section: &Assembly, figured: &[Figures<'_>]) -> Value {
    let stations: Vec<Value> = (section.line.stations.iter())
        .map(|station| {
            let own = figured
                .iter()
                .filter(|figures| figures.cycle.station == station.id);
            let (cycles, revisions, decisions) = own.fold(
                (0, 0, Decided::default()),
                |(cycles, revisions, decisions), figures| {
                    (
                        cycles + 1,
                        revisions + figures.revisions,
                        add(decisions, figures.decisions),
                    )
                },
            );
            json!({
                "station": station.id.as_str(),
                "cycles": cycles,
                "revisions": revisions,
                "decisions": decided(decisions),
            })
        })
        .collect();
    let returns: Vec<Value> = figured
        .iter()
        .filter_map(|figures| {
            let Ending::Returned(key) = &figures.cycle.end.as_ref()?.how else {
                return None;
            };
            let back = section.returns.iter().find(|back| back.key == *key)?;
            Some(json!({
                "cycle": figures.cycle.key.to_string(),
                "from": back.from.as_str(),
                "to": back.to.as_str(),
            }))
        })
        .collect();
    let all = (figured.iter()).fold(Decided::default(), |all, figures| {
        add(all, figures.decisions)
    });
    json!({
        "stations": stations,
        "cycles": figured.len(),
        "revisions": figured.iter().map(|figures| figures.revisions).sum::<usize>(),
        "decisions": decided(all),
        "returns": returns,
        "specDiffs": super::render_spec_diff::approved(log),
    })
}
