//! A run's summary, as an agent writes it in a batch (the Feature "Record an Assembly's checks"):
//! `{"kind": "summary", "run": "<run key>", "markdown": "…"}`, what a run of a declared check
//! found. It is no block: it names the run it sums up and has neither an id nor a stage, so a
//! batch's summaries are read apart from its blocks.

use serde_json::Value;

use super::fields::{Fault, Fields};
use crate::record::keys::RunKey;

/// The kind of a batch's item that sums up a run.
pub const KIND: &str = "summary";

/// One summary of a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryInput {
    /// Where the batch holds it, as `#<n>`.
    pub place: String,
    pub run: RunKey,
    /// What the run found, in Markdown that holds no raw HTML.
    pub markdown: String,
}

/// The batch `batch` without its summaries, and each summary it holds, or the faults of those
/// that do not read. A batch that is not a list is given back as it is, for the blocks' reader
/// to refuse.
pub fn split(batch: &Value) -> (Value, Result<Vec<SummaryInput>, Vec<Fault>>) {
    let Value::Array(items) = batch else {
        return (batch.clone(), Ok(Vec::new()));
    };
    let mut blocks = Vec::new();
    let mut summaries = Vec::new();
    let mut faults = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match item {
            Value::Object(map) if map.get("kind").and_then(Value::as_str) == Some(KIND) => {
                match read(map, format!("#{}", index + 1)) {
                    Ok(summary) => summaries.push(summary),
                    Err(found) => faults.extend(found),
                }
            }
            _ => blocks.push(item.clone()),
        }
    }
    let read = if faults.is_empty() {
        Ok(summaries)
    } else {
        Err(faults)
    };
    (Value::Array(blocks), read)
}

fn read(map: &serde_json::Map<String, Value>, place: String) -> Result<SummaryInput, Vec<Fault>> {
    let mut fields = Fields::new(map, place.clone());
    fields.raw("kind");
    let run = if let Some(value) = fields.raw("run") {
        fields.key("run", value).map(RunKey::new)
    } else {
        fields.fault("run", "is required: a summary names the run it sums up");
        None
    };
    let markdown = fields.plain_markdown("markdown");
    if markdown.is_none() && !fields.has_fault_at("markdown") {
        fields.fault("markdown", "is required");
    }
    let faults = fields.finish();
    match (run, markdown) {
        (Some(run), Some(markdown)) if faults.is_empty() => Ok(SummaryInput {
            place,
            run,
            markdown,
        }),
        _ => Err(faults),
    }
}
