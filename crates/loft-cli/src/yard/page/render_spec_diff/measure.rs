//! The measure of an Assembly's spec diff as a read gives it (the Feature "Size the work"): the
//! size its nodes measure with the numbers of Features, Requirements and criteria it came from,
//! beside the size the agreed intent holds, and for a main Assembly each part's measure, each
//! sub-assembly's beside the size the split gives it and the main's own last; and the flag a
//! measure of L or XL raises, calling for a split or for a change of the split.

use serde_json::{Map, Value, json};
use yardlog::YardLog;
use yardlog::assembly::sizing::measure::{self, Flag, Measure, PartMeasure, Whose};
use yardlog::record::answer::Answer;
use yardlog::record::datum::Datum;

use crate::yard::page::put;

/// Adds to `fields` the measure of the spec diff whose `spec-change` view recorded `report`, of
/// the Assembly whose Yard Log is `log`, with its parts as `answer` gives the answer of the
/// approval that follows that view where one does, as `measure`, and what it calls for as `flag`
/// where it calls for anything; neither for a sub-assembly's spec diff. `answer` is asked only
/// where the parts are measured.
pub(super) fn onto<'b>(
    fields: &mut Map<String, Value>,
    log: &YardLog,
    report: &Datum,
    answer: impl FnOnce() -> Option<&'b Answer>,
) {
    let Some(measured) = measure::of(log, report, answer) else {
        return;
    };
    let mut measure = figures(measured.whole);
    let intent = measured.intent.map(|size| json!(size.as_str()));
    put(&mut measure, "intentSize", intent);
    let parts = (measured.parts.as_ref()).map(|parts| parts.iter().map(part).collect());
    put(&mut measure, "parts", parts);
    fields.insert("measure".to_owned(), Value::Object(measure));
    put(fields, "flag", measured.flag.as_ref().map(flagged));
}

/// The size `measure` gives and the numbers it came from.
fn figures(measure: Measure) -> Map<String, Value> {
    [
        ("size", json!(measure.size.as_str())),
        ("features", json!(measure.features)),
        ("requirements", json!(measure.requirements)),
        ("criteria", json!(measure.criteria)),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

/// Whose a part of a main Assembly's spec diff is, as a read names it: a sub-assembly's by its
/// number and its name, where the split gives one; the main's own as the main's; and as dropped
/// where `dropped` says.
pub fn whose_part(whose: Whose<'_>, dropped: bool) -> Map<String, Value> {
    let mut fields = Map::new();
    match whose {
        Whose::Sub { number, name, .. } => {
            fields.insert("subAssembly".to_owned(), json!(number));
            put(&mut fields, "name", name.map(|name| json!(name)));
        }
        Whose::Main => put(&mut fields, "main", Some(json!(true))),
    }
    put(&mut fields, "dropped", dropped.then_some(json!(true)));
    fields
}

/// One part with its measure, a sub-assembly's beside the size the split gives it; a dropped
/// sub-assembly's only as dropped.
fn part(part: &PartMeasure<'_>) -> Value {
    let Some(measure) = part.measure else {
        return Value::Object(whose_part(part.whose, true));
    };
    let mut fields = whose_part(part.whose, false);
    fields.extend(figures(measure));
    if let Whose::Sub { planned, .. } = part.whose {
        put(
            &mut fields,
            "splitSize",
            planned.map(|size| json!(size.as_str())),
        );
    }
    Value::Object(fields)
}

/// What `flag` calls for: a split, with the size the spec diff measures, or a change of the
/// split, with each part that measures L or XL and its size.
fn flagged(flag: &Flag<'_>) -> Value {
    match flag {
        Flag::Split(size) => json!({"calls": "split", "size": size.as_str()}),
        Flag::ChangeOfSplit(raised) => {
            let parts: Vec<Value> = (raised.iter())
                .map(|(whose, size)| {
                    let mut fields = whose_part(*whose, false);
                    fields.insert("size".to_owned(), json!(size.as_str()));
                    Value::Object(fields)
                })
                .collect();
            json!({"calls": "change of split", "parts": parts})
        }
    }
}
