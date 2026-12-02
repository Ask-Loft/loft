//! A `loft` block's version as the results give it: the view, what the agent asked for, where
//! and when the report was computed, and the report as `loft` gave it, or, in a read without
//! `--reports`, its size and the number of items of each list it counts.

use serde_json::{Map, Value, json};
use yardlog::record::body::{Loft, Reason, Recorded};

use super::render::{put, text};

pub fn loft(loft: &Loft) -> Value {
    let mut fields = Map::new();
    fields.insert("view".to_owned(), json!(loft.view.as_str()));
    put(&mut fields, "note", text(loft.note.as_ref()));
    put(&mut fields, "base", text(loft.base.as_ref()));
    put(&mut fields, "decision", text(loft.decision.as_ref()));
    let reasons: Vec<Value> = loft.reasons.iter().map(reason).collect();
    fields.insert("reasons".to_owned(), Value::Array(reasons));
    fields.insert("recorded".to_owned(), recorded(&loft.recorded));
    fields.insert("report".to_owned(), Value::from(&loft.report));
    Value::Object(fields)
}

fn reason(reason: &Reason) -> Value {
    json!({ "rule": reason.rule, "key": reason.key.to_string(), "reason": reason.reason })
}

fn recorded(recorded: &Recorded) -> Value {
    let mut fields = Map::new();
    put(&mut fields, "commit", text(recorded.commit.as_ref()));
    put(&mut fields, "branch", text(recorded.branch.as_ref()));
    fields.insert("dirty".to_owned(), json!(recorded.dirty));
    put(&mut fields, "stateRoot", text(recorded.state_root.as_ref()));
    fields.insert("loft".to_owned(), json!(recorded.loft));
    fields.insert("at".to_owned(), json!(recorded.at.to_string()));
    Value::Object(fields)
}

/// Gives each `loft` block's report in `stages`, in its current version and in each version
/// listed, by its size in bytes as JSON and the counts it keeps of its lists, in place of the
/// report itself.
pub fn without_reports(stages: &mut Value) {
    let blocks = stages
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(|stage| stage["blocks"].as_array_mut())
        .flatten()
        .filter(|block| block["kind"] == "loft");
    for block in blocks {
        sized(block.get_mut("version"));
        let versions = block.get_mut("versions").and_then(Value::as_array_mut);
        for version in versions.into_iter().flatten() {
            sized(Some(version));
        }
    }
}

/// Gives the report of a version's body by its size, and by its counts where it keeps them.
fn sized(version: Option<&mut Value>) {
    let Some(fields) = version
        .and_then(|version| version.get_mut("body"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if let Some(report) = fields.remove("report") {
        let bytes = serde_json::to_vec(&report).map_or(0, |bytes| bytes.len());
        fields.insert("reportBytes".to_owned(), json!(bytes));
        if let Some(counts) = report.get("counts").and_then(Value::as_object) {
            let counts: Vec<Value> = counts
                .iter()
                .map(|(list, items)| json!({ "list": list, "items": items }))
                .collect();
            fields.insert("reportCounts".to_owned(), Value::Array(counts));
        }
    }
}
