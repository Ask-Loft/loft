//! The measure of an Assembly's spec diff as a read gives it (the Feature "Size the work"): the
//! size its nodes measure with the numbers of Features, Requirements and criteria it came from,
//! beside the size the agreed intent holds, and for a main Assembly each part's measure, each
//! sub-assembly's beside the size the split gives it and the main's own last.

use serde_json::{Map, Value, json};
use yardlog::YardLog;
use yardlog::assembly::sizing::measure::{self, Measure, PartMeasure, Whose};
use yardlog::record::answer::Answer;
use yardlog::record::datum::Datum;

/// The measure of the spec diff whose `spec-change` view recorded `report`, of the Assembly whose
/// Yard Log is `log`, with its parts as `answer`, the answer of the approval that follows that
/// view where one does, gives them; none for a sub-assembly's spec diff.
pub(super) fn of(log: &YardLog, report: &Datum, answer: Option<&Answer>) -> Option<Value> {
    let measured = measure::of(log, report, answer)?;
    let mut fields = figures(measured.whole);
    if let Some(size) = measured.intent {
        fields.insert("intentSize".to_owned(), json!(size.as_str()));
    }
    if let Some(parts) = &measured.parts {
        fields.insert("parts".to_owned(), parts.iter().map(part).collect());
    }
    Some(Value::Object(fields))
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

/// One part with its measure: a sub-assembly's by its number and name, beside the size the split
/// gives it, or only as dropped; the main's own as the main's.
fn part(part: &PartMeasure<'_>) -> Value {
    let mut fields = part.measure.map(figures).unwrap_or_default();
    match part.whose {
        Whose::Sub {
            number,
            name,
            planned,
        } => {
            fields.insert("subAssembly".to_owned(), json!(number));
            if let Some(name) = name {
                fields.insert("name".to_owned(), json!(name));
            }
            match (part.measure, planned) {
                (None, _) => {
                    fields.insert("dropped".to_owned(), json!(true));
                }
                (Some(_), Some(size)) => {
                    fields.insert("splitSize".to_owned(), json!(size.as_str()));
                }
                (Some(_), None) => {}
            }
        }
        Whose::Main => {
            fields.insert("main".to_owned(), json!(true));
        }
    }
    Value::Object(fields)
}
