//! What a session spent before a Yard Log kept its first event (the Feature "Count the tokens
//! Yard Log took"): its model requests' counts by agent and model. The page server holds them
//! while no Yard Log keeps the session's events, and the first Yard Log that keeps one counts them
//! in its totals file under `before`, apart from every other count it holds.

use std::collections::BTreeMap;

use loft_common::yaml::Out;
use serde_json::Value;

use super::{Request, Who};
use crate::session::usage::Counts;

/// The counts of the requests made before a Yard Log kept the session's first event, by the
/// agent that made each and the model that answered it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Before(BTreeMap<(Who, String), Counts>);

impl Before {
    /// Counts `request` toward its agent and model, as the totals count it toward theirs; says
    /// whether it counted.
    pub fn count(&mut self, request: &Request<'_>) -> bool {
        let Some((who, tokens)) = request.counted() else {
            return false;
        };
        self.0
            .entry((who, request.model.to_owned()))
            .or_default()
            .add(tokens);
        true
    }

    /// Adds every count of `other`.
    pub fn add(&mut self, other: &Self) {
        for (agent, tokens) in &other.0 {
            self.0.entry(agent.clone()).or_default().add(*tokens);
        }
    }

    /// Whether no request was counted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Makes each count what `map` makes of it.
    pub fn map_counts(&mut self, map: impl Fn(Counts) -> Counts) {
        for tokens in self.0.values_mut() {
            *tokens = map(*tokens);
        }
    }

    /// Reads the rows of a totals file's `before`, or of the line of a session's event log that
    /// carries them, as JSON.
    #[must_use]
    pub fn read(rows: &Value) -> Self {
        let rows = rows.as_array().into_iter().flatten().map(|row| {
            let model = row["model"].as_str().unwrap_or("unknown").to_owned();
            ((Who::from_fields(row), model), Counts::from_fields(row))
        });
        Self(rows.collect())
    }

    /// The rows, each agent on each model with its four counts, as a totals file holds them.
    #[must_use]
    pub fn rows(&self) -> Vec<Out> {
        self.0
            .iter()
            .map(|((who, model), tokens)| {
                let mut fields = who.fields();
                fields.push(("model", Out::Token(model.clone())));
                fields.extend(tokens.fields());
                Out::Mapping(fields)
            })
            .collect()
    }

    /// The rows as JSON, as [`Before::read`] reads them.
    #[must_use]
    pub fn json(&self) -> Value {
        let rows = self.0.iter().map(|((who, model), tokens)| {
            let mut row = tokens.json();
            let names = who
                .fields()
                .into_iter()
                .filter_map(|(name, value)| match value {
                    Out::Token(text) => Some((name, text)),
                    _ => None,
                });
            for (name, text) in names {
                row[name] = Value::String(text);
            }
            row["model"] = Value::String(model.clone());
            row
        });
        Value::Array(rows.collect())
    }
}
