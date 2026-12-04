//! The counts a host reports for a request beside its four token counts (the Feature "Count what
//! an Assembly cost"): cache writes by their lifetime, web searches and fetches, thinking tokens
//! reported apart, and the tool calls it made by tool. A count the host does not report is
//! absent, never zero.

use std::collections::BTreeMap;

use loft_common::yaml::Out;
use serde_json::{Map, Value};

/// The named counts, in the order a file writes them.
pub const NAMED: [&str; 5] = [
    "cacheWrite5m",
    "cacheWrite1h",
    "webSearches",
    "webFetches",
    "thinking",
];

/// A request's other counts, or what several requests' add up to: each named count where some
/// request reported it, and the calls made of each tool.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Others {
    named: BTreeMap<&'static str, u64>,
    tools: BTreeMap<String, u64>,
}

impl Others {
    /// One request's other counts as its event gives them: `others`, a mapping of the named
    /// counts, and `tools`, the name of each tool it called. A count that is absent, or anything
    /// but a whole number, is not reported.
    #[must_use]
    pub fn read(others: Option<&Value>, tools: Option<&Value>) -> Self {
        let mut read = Self::default();
        if let Some(others) = others.and_then(Value::as_object) {
            read.named = named(others);
        }
        for tool in tools.and_then(Value::as_array).into_iter().flatten() {
            if let Some(name) = tool.as_str() {
                *read.tools.entry(name.to_owned()).or_default() += 1;
            }
        }
        read
    }

    /// Reads what [`Others::fields`] wrote, as JSON.
    #[must_use]
    pub fn from_fields(value: &Value) -> Self {
        let Some(fields) = value.as_object() else {
            return Self::default();
        };
        let tools = fields.get("tools").and_then(Value::as_array);
        let tools = tools
            .into_iter()
            .flatten()
            .filter_map(|tool| Some((tool["tool"].as_str()?.to_owned(), tool["calls"].as_u64()?)));
        Self {
            named: named(fields),
            tools: tools.collect(),
        }
    }

    /// Whether no count is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.named.is_empty() && self.tools.is_empty()
    }

    /// The count named `name`, where some request reported it.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<u64> {
        self.named.get(name).copied()
    }

    /// The calls made of each tool, by its name.
    #[must_use]
    pub const fn tools(&self) -> &BTreeMap<String, u64> {
        &self.tools
    }

    /// Adds another request's, or another sum's, counts.
    pub fn add(&mut self, other: &Self) {
        for (name, value) in &other.named {
            let sum = self.named.entry(name).or_default();
            *sum = sum.saturating_add(*value);
        }
        for (tool, calls) in &other.tools {
            let sum = self.tools.entry(tool.clone()).or_default();
            *sum = sum.saturating_add(*calls);
        }
    }

    /// The counts held, each named one as a whole number and the tools as a list of each tool's
    /// calls; none where none is held.
    #[must_use]
    pub fn fields(&self) -> Vec<(&'static str, Out)> {
        let mut fields: Vec<(&'static str, Out)> = NAMED
            .iter()
            .filter_map(|name| Some((*name, Out::Integer(self.named(name)?))))
            .collect();
        if !self.tools.is_empty() {
            let tools = self.tools.iter().map(|(tool, calls)| {
                Out::Mapping(vec![
                    ("tool", Out::Token(tool.clone())),
                    ("calls", Out::Integer(*calls)),
                ])
            });
            fields.push(("tools", Out::Sequence(tools.collect())));
        }
        fields
    }

    /// The fields of [`Others::fields`] as JSON.
    #[must_use]
    pub fn json(&self) -> Value {
        let mut fields = Map::new();
        for name in NAMED {
            if let Some(value) = self.named(name) {
                fields.insert(name.to_owned(), Value::from(value));
            }
        }
        if !self.tools.is_empty() {
            let tools = self
                .tools
                .iter()
                .map(|(tool, calls)| serde_json::json!({ "tool": tool, "calls": calls }));
            fields.insert("tools".to_owned(), Value::Array(tools.collect()));
        }
        Value::Object(fields)
    }
}

/// Each named count `fields` holds as a whole number.
fn named(fields: &Map<String, Value>) -> BTreeMap<&'static str, u64> {
    NAMED
        .iter()
        .filter_map(|name| Some((*name, fields.get(*name)?.as_u64()?)))
        .collect()
}
