//! Each agent's sums apart, as an Assembly's costs show them (the Feature "Count what an Assembly
//! cost"): the main agent of each host, and each subagent by its session, its id and its type,
//! for every model and provider it ran on. The plain breakdown sums subagents by their type; this
//! one never joins two subagents.

use serde_json::{Value, json};
use yardlog::session::usage::Counts;

use super::{UNKNOWN, array};

/// The agents' rows, in the order they were met.
#[derive(Default)]
pub struct Apart(Vec<Row>);

/// One agent on one model and provider: a main agent by its host alone, a subagent also by its
/// session, its id and its type.
#[derive(PartialEq, Eq)]
struct Who {
    host: String,
    subagent: Option<(String, String, String)>,
    model: String,
    provider: String,
}

struct Row {
    who: Who,
    tokens: Counts,
}

impl Apart {
    /// Adds each agent of the totals file `file`, as JSON.
    pub fn add(&mut self, file: &Value) {
        let text = |value: &Value| value.as_str().unwrap_or(UNKNOWN).to_owned();
        for agent in array(file, "agents") {
            let id = agent["agent"].as_str().unwrap_or("main");
            let subagent = (id != "main").then(|| {
                let kind = agent["type"].as_str().unwrap_or("subagent").to_owned();
                (text(&file["session"]), id.to_owned(), kind)
            });
            let who = Who {
                host: text(&file["host"]),
                subagent,
                model: text(&agent["model"]),
                provider: text(&agent["provider"]),
            };
            let at = (self.0.iter().position(|row| row.who == who)).unwrap_or_else(|| {
                self.0.push(Row {
                    who,
                    tokens: Counts::default(),
                });
                self.0.len() - 1
            });
            self.0[at].tokens.add(Counts::from_fields(agent));
        }
    }

    /// The rows: each host's main agent first, then each subagent by its session, its id and its
    /// model.
    pub fn json(mut self) -> Value {
        self.0.sort_by(|a, b| {
            let key = |row: &Row| {
                (
                    row.who.subagent.is_some(),
                    row.who.subagent.clone(),
                    row.who.host.clone(),
                    row.who.model.clone(),
                )
            };
            key(a).cmp(&key(b))
        });
        let rows = self.0.iter().map(|row| {
            let mut entry = json!({
                "host": row.who.host,
                "agent": "main",
                "model": row.who.model,
                "provider": row.who.provider,
                "tokens": row.tokens.json(),
            });
            if let Some((session, id, kind)) = &row.who.subagent {
                entry["session"] = json!(session);
                entry["agent"] = json!(id);
                entry["type"] = json!(kind);
            }
            entry
        });
        Value::Array(rows.collect())
    }
}
