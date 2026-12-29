//! An `approval`'s document as a read gives it beside its words (the Features "Agree the intent"
//! and "Specify the intent"): an intent's points, what it leaves out, its split and its size, and
//! a spec diff's answer to the intent.

use serde_json::{Map, Value, json};
use yardlog::assembly::answered;
use yardlog::assembly::sizing::shipped::reach_json;
use yardlog::record::answer::{Answer, Met};
use yardlog::record::body::Approval;
use yardlog::record::intent::{Intent, Reasoned, Sizing};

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
    let mut fields = listed([
        ("aims", aims.collect::<Vec<_>>()),
        ("keeps", keeps.collect()),
        ("leavesOut", reasoned(&approval.intent.leaves_out)),
        ("split", split(&approval.intent)),
    ]);
    fields.extend(answer_fields(&approval.answer));
    if let Some(sizing) = &approval.intent.size {
        fields.insert("size".to_owned(), size(sizing));
    }
    fields
}

/// A spec diff's answer to the intent as a read gives it: each point it answers, with the nodes
/// that meet it and how, then what it leaves open. A list that holds nothing is left out.
pub fn answer_fields(answer: &Answer) -> Map<String, Value> {
    let met = |met: &Met| {
        let keys: Vec<String> = met.met_by.iter().map(ToString::to_string).collect();
        let mut entry = json!({ "to": met.to, "metBy": keys });
        if let Some(because) = &met.because {
            entry["because"] = json!(because);
        }
        entry
    };
    listed([
        ("answers", answer.answers.iter().map(met).collect()),
        ("open", reasoned(&answer.open)),
    ])
}

/// The fields of the lists `lists`, by their names, leaving out each that holds nothing.
fn listed<const N: usize>(lists: [(&str, Vec<Value>); N]) -> Map<String, Value> {
    (lists.into_iter())
        .filter(|(_, list)| !list.is_empty())
        .map(|(name, list)| (name.to_owned(), Value::Array(list)))
        .collect()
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
            if !planned.waits_on.is_empty() {
                entry["waitsOn"] = json!(planned.waits_on);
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
