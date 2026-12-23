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

/// Adds to `fields` the measure of the spec diff whose `spec-change` view recorded `report`, of
/// the Assembly whose Yard Log is `log`, with its parts as `answer`, the answer of the approval
/// that follows that view where one does, gives them, as `measure`, and what it calls for as
/// `flag` where it calls for anything; neither for a sub-assembly's spec diff.
pub(super) fn onto(
    fields: &mut Map<String, Value>,
    log: &YardLog,
    report: &Datum,
    answer: Option<&Answer>,
) {
    let Some(measured) = measure::of(log, report, answer) else {
        return;
    };
    let mut measure = figures(measured.whole);
    if let Some(size) = measured.intent {
        measure.insert("intentSize".to_owned(), json!(size.as_str()));
    }
    if let Some(parts) = &measured.parts {
        measure.insert("parts".to_owned(), parts.iter().map(part).collect());
    }
    fields.insert("measure".to_owned(), Value::Object(measure));
    if let Some(flag) = &measured.flag {
        fields.insert("flag".to_owned(), flagged(flag));
    }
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

/// Whose a part is: a sub-assembly's by its number and its name, where the split gives one; the
/// main's own as the main's.
fn named(whose: Whose<'_>) -> Map<String, Value> {
    let mut fields = Map::new();
    match whose {
        Whose::Sub { number, name, .. } => {
            fields.insert("subAssembly".to_owned(), json!(number));
            if let Some(name) = name {
                fields.insert("name".to_owned(), json!(name));
            }
        }
        Whose::Main => {
            fields.insert("main".to_owned(), json!(true));
        }
    }
    fields
}

/// One part with its measure, a sub-assembly's beside the size the split gives it; a dropped
/// sub-assembly's only as dropped.
fn part(part: &PartMeasure<'_>) -> Value {
    let mut fields = named(part.whose);
    match (part.measure, part.whose) {
        (None, _) => {
            fields.insert("dropped".to_owned(), json!(true));
        }
        (Some(measure), whose) => {
            fields.extend(figures(measure));
            if let Whose::Sub {
                planned: Some(size),
                ..
            } = whose
            {
                fields.insert("splitSize".to_owned(), json!(size.as_str()));
            }
        }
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
                    let mut fields = named(*whose);
                    fields.insert("size".to_owned(), json!(size.as_str()));
                    Value::Object(fields)
                })
                .collect();
            json!({"calls": "change of split", "parts": parts})
        }
    }
}
