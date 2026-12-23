//! A T3 delegate: the main agent of a session that an agent launched through T3 Code's
//! `delegate_task`. Its host tells of a main agent like any other, so the machine keeps who
//! launched it, in `~/.yard/delegates.json`, and the files of its session name the launcher.

use std::collections::BTreeMap;

use loft_common::yaml::Out;
use serde_json::{Map, Value, json};

use crate::Agent;
use crate::actor::identity;

/// What stands for a launcher that is not known.
const UNKNOWN: &str = "unknown";

/// The role that names no kind of child, since Yard Log names a main agent by it.
const MAIN: &str = "main";

/// What is known of a T3 delegate's launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delegate {
    /// The agent that launched it; none where it is not known.
    pub launcher: Option<Agent>,
    /// The role the launcher gave it, where it gave one.
    pub role: Option<String>,
}

/// The fields that name an agent: its host and session and, for a subagent, its id and type.
fn agent_fields(agent: &Agent) -> Vec<(&'static str, &str)> {
    let mut fields = vec![("host", &*agent.host), ("session", &*agent.session)];
    if let Some(sub) = &agent.subagent {
        fields.extend([("agent", &*sub.id), ("agentType", &*sub.kind)]);
    }
    fields
}

impl Delegate {
    /// The role kept of a delegate that is given `role`: none where that names no kind of child.
    #[must_use]
    pub fn kept_role(role: &str) -> Option<String> {
        let role = role.trim();
        (!role.is_empty() && role != MAIN).then(|| role.to_owned())
    }

    /// Reads what [`Self::json`] or [`Self::yaml`] wrote; none where `value` names no launcher
    /// and does not say that it is not known.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let launcher = match value.get("launcher")? {
            Value::String(unknown) if unknown == UNKNOWN => None,
            named => Some(identity::agent(named).ok()?),
        };
        Some(Self {
            launcher,
            role: value["role"].as_str().and_then(Self::kept_role),
        })
    }

    /// What the delegate goes by as a type of subagent: its role, or `delegate` where none is known.
    #[must_use]
    pub fn kind(&self) -> &str {
        self.role.as_deref().unwrap_or("delegate")
    }

    #[must_use]
    pub fn json(&self) -> Value {
        let launcher = self.launcher.as_ref().map(agent_fields).map(|fields| {
            let fields = fields.into_iter();
            Value::Object(
                fields
                    .map(|(name, text)| (name.to_owned(), json!(text)))
                    .collect(),
            )
        });
        let mut fields = Map::new();
        fields.insert(
            "launcher".to_owned(),
            launcher.unwrap_or_else(|| json!(UNKNOWN)),
        );
        if let Some(role) = &self.role {
            fields.insert("role".to_owned(), json!(role));
        }
        Value::Object(fields)
    }

    /// The delegate as a file of its session holds it.
    #[must_use]
    pub fn yaml(&self) -> Out {
        let launcher = self.launcher.as_ref().map(agent_fields).map(|fields| {
            let fields = fields.into_iter().map(|(name, text)| match name {
                "host" => (name, Out::Token(text.to_owned())),
                _ => (name, Out::Text(text.to_owned())),
            });
            Out::Mapping(fields.collect())
        });
        let mut fields = vec![(
            "launcher",
            launcher.unwrap_or_else(|| Out::Token(UNKNOWN.to_owned())),
        )];
        if let Some(role) = &self.role {
            fields.push(("role", Out::Text(role.clone())));
        }
        Out::Mapping(fields)
    }
}

/// The delegate of each session `~/.yard/delegates.json` links, with the directory it was launched
/// from, by its session key; an entry that is no delegate is passed over.
pub(super) fn linked(bytes: Option<&[u8]>) -> BTreeMap<String, (Delegate, String)> {
    let file: Option<Value> = bytes.and_then(|bytes| serde_json::from_slice(bytes).ok());
    let links = file.as_ref().and_then(|file| file["links"].as_object());
    links
        .into_iter()
        .flatten()
        .filter_map(|(session, link)| {
            let dir = link["dir"].as_str().unwrap_or_default().to_owned();
            Some((session.clone(), (Delegate::read(link)?, dir)))
        })
        .collect()
}
