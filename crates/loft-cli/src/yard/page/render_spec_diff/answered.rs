//! An intent's points and a spec diff's answer to them as a read gives them (the Features "Agree
//! the intent" and "Specify the intent"): the fields of the two `approval` blocks that hold them,
//! and what `loft` derives of an answer, which is the nodes beyond the intent.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use yardlog::assembly::shipped::reach_json;
use yardlog::assembly::{answered, gates};
use yardlog::log::{Block, Version};
use yardlog::record::answer::{Answer, Met};
use yardlog::record::body::{Approval, Body};
use yardlog::record::datum::Datum;
use yardlog::record::intent::{Intent, Reasoned, Sizing};
use yardlog::record::line::SPEC_APPROVED;
use yardlog::{Key, YardLog, query};

use super::{lists, loft};

/// The fields of the document `approval` sends the person, beside its words: an intent's aims and
/// what it keeps, each with its number, what it leaves out, its split and its size; a spec diff's
/// answer. A list that holds nothing is left out.
pub fn document_fields(approval: &Approval) -> Map<String, Value> {
    let (aims, keeps): (Vec<_>, Vec<_>) =
        answered::points(&approval.intent).partition(|point| point.is_aim);
    let aims = aims.into_iter().map(|point| {
        let mut aim = json!({ "number": point.number, "aim": point.words });
        if let Some(because) = point.because {
            aim["because"] = json!(because);
        }
        aim
    });
    let keeps =
        (keeps.into_iter()).map(|point| json!({ "number": point.number, "what": point.words }));
    let met = |met: &Met| {
        let keys: Vec<String> = met.met_by.iter().map(ToString::to_string).collect();
        let mut entry = json!({ "to": met.to, "metBy": keys });
        if let Some(because) = &met.because {
            entry["because"] = json!(because);
        }
        entry
    };
    let mut fields: Map<String, Value> = [
        ("aims", aims.collect::<Vec<_>>()),
        ("keeps", keeps.collect()),
        ("leavesOut", reasoned(&approval.intent.leaves_out)),
        ("split", split(&approval.intent)),
        ("answers", approval.answer.answers.iter().map(met).collect()),
        ("open", reasoned(&approval.answer.open)),
    ]
    .into_iter()
    .filter(|(_, list)| !list.is_empty())
    .map(|(name, list)| (name.to_owned(), Value::Array(list)))
    .collect();
    if let Some(sizing) = &approval.intent.size {
        fields.insert("size".to_owned(), size(sizing));
    }
    fields
}

/// An intent's size, where it came from and the reach it was sized by, which a size the main's
/// split gave a sub-assembly has none of.
fn size(sizing: &Sizing) -> Value {
    let mut given = json!({
        "size": sizing.size.as_str(),
        "source": sizing.source.as_str(),
    });
    if let Some(reach) = sizing.reach {
        given["reach"] = reach_json(reach);
    }
    given
}

/// Each sub-assembly of the split of `intent` with its number, from 1, and each of its parts it
/// gives.
fn split(intent: &Intent) -> Vec<Value> {
    answered::subs(intent)
        .map(|(number, planned)| {
            let mut entry = json!({ "number": number });
            if let Some(name) = &planned.name {
                entry["name"] = json!(name);
            }
            if !planned.aims.is_empty() {
                entry["aims"] = json!(planned.aims);
            }
            if let Some(size) = planned.size {
                entry["size"] = json!(size.as_str());
            }
            if let Some(hidden_by) = &planned.hidden_by {
                entry["hiddenBy"] = json!(hidden_by);
            }
            entry
        })
        .collect()
}

fn reasoned(things: &[Reasoned]) -> Vec<Value> {
    (things.iter())
        .map(|thing| match &thing.because {
            Some(because) => json!({ "what": thing.what, "because": because }),
            None => json!({ "what": thing.what }),
        })
        .collect()
}

/// How the spec diff of `log` answers the intent: the version of the intent it answers, and the
/// nodes beyond it, each with the decisions that bear on it, by `sent`, its `approval` as [`sent`]
/// gives it. None where that `approval` holds no answer.
pub(super) fn of(log: &YardLog, sent: Option<(&Block, &Version)>) -> Option<Value> {
    let (block, version) = sent?;
    let answer = answer(version)?;
    let mut fields = json!({ "beyond": beyond(log, (block, version), answer) });
    if let Some((intent, agreed)) = gates::intent_at(log, version) {
        fields["intent"] =
            json!({ "block": intent.key.to_string(), "version": agreed.key.to_string() });
    }
    Some(fields)
}

/// The keys of the nodes beyond the intent of the spec diff of `log`.
pub fn beyond_the_intent(log: &YardLog) -> Vec<Key> {
    let found = sent(log).and_then(|(block, version)| {
        let report = report(log, block, version)?;
        Some(answered::beyond(log, answer(version)?, report))
    });
    (found.into_iter().flatten())
        .map(|beyond| beyond.node)
        .collect()
}

/// The keys of the nodes the spec diff of `log` names in its answer to the intent.
pub fn answer_names(log: &YardLog) -> BTreeSet<Key> {
    (sent(log)
        .and_then(|(_, version)| answer(version))
        .into_iter())
    .flat_map(answered::named)
    .collect()
}

/// The version of the spec diff's `approval`, `sent` as [`sent`] gives it, where it followed the
/// `spec-change` view `view` when it was written ([`query::followed_view`]); never where it
/// followed another view, though a view placed before it since stands between them.
pub(super) fn following<'a>(
    log: &YardLog,
    sent: Option<(&Block, &'a Version)>,
    view: &Block,
) -> Option<&'a Version> {
    let (block, version) = sent?;
    let (followed, _) = query::followed_view(log, block, version)?;
    (followed.key == view.key).then_some(version)
}

/// The `spec-change` view the `approval` serving spec approved followed when it was written, and
/// the one version it keeps, while that approval waits on the person.
pub(super) fn waiting_view(log: &YardLog) -> Option<(&Block, &Version)> {
    let (block, version) = sent(log)?;
    let waiting =
        query::open_holder(log, block.key).is_some() && query::counted(log, block).is_none();
    waiting
        .then(|| query::followed_view(log, block, version))
        .flatten()
}

/// The `approval` that serves spec approved and its version: the one the person approved, while
/// the gate stands passed; else the one written last.
pub(super) fn sent(log: &YardLog) -> Option<(&Block, &Version)> {
    let latest = || {
        (log.blocks())
            .filter(|block| gates::served(block).is_some_and(|gate| gate.as_str() == SPEC_APPROVED))
            .map(|block| (block, block.current()))
            .max_by_key(|(_, version)| (version.act.at, version.act.revision))
    };
    gates::spec_approval(log).or_else(latest)
}

/// The answer an `approval`'s `version` holds, where it answers any point.
fn answer(version: &Version) -> Option<&Answer> {
    match &version.body {
        Body::Approval(approval) => {
            Some(&approval.answer).filter(|answer| !answer.answers.is_empty())
        }
        _ => None,
    }
}

/// The report of the `spec-change` view that the version `version` of the block `approval`
/// followed when it was written.
fn report<'a>(log: &'a YardLog, approval: &Block, version: &Version) -> Option<&'a Datum> {
    let (_, view) = query::followed_view(log, approval, version)?;
    loft(view).map(|loft| &loft.report)
}

fn beyond(log: &YardLog, (approval, version): (&Block, &Version), answer: &Answer) -> Value {
    let Some(report) = report(log, approval, version) else {
        return json!([]);
    };
    let entries: Vec<Value> = lists(&Value::from(report)).into_iter().flatten().collect();
    (answered::beyond(log, answer, report).into_iter())
        .map(|beyond| {
            let key = beyond.node.to_string();
            let node = entries.iter().find(|entry| entry["key"] == key);
            let decisions: Vec<String> = (beyond.decisions.iter())
                .map(|block| block.key.to_string())
                .collect();
            json!({ "node": node, "decisions": decisions })
        })
        .collect()
}
