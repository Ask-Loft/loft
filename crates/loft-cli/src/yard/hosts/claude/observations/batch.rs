//! A batch of the Loft mod's observations, version 1, read whole before anything is translated
//! or posted. An observation holds only what Claude Code reported of an event that the
//! translator needs: its id, kind, session, directory and time, its subagent and turn, a tool's
//! name, call and the few fields of its input that tell what it reads or edits, whether it
//! failed, a request's model, tools and counters with the host's version and provider, a turn's
//! usage, and how many observations the mod dropped before it, with how many model requests were
//! among them. Any other field, a prompt, an answer or a tool's whole input or result, refuses the
//! batch, as does a field its kind or its tool does not carry. A refusal names every observation at
//! fault.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use yardlog::Time;
use yardlog::actor::identity::is_session_id;

use super::super::provider::{PROVIDER, SHELL, actor, telling, work};
use super::refusal::Refused;
use crate::yard::commands::protocol::OBSERVATIONS;
use crate::yard::hosts::translator::{
    Acts, Counters, Ended, Invalid, Moment, Observation, Requested, Scene, Service, Tool,
};
use crate::yard::session::digest;

/// The most observations one batch holds, as the mod keeps at most so many.
const MOST: usize = 1000;

/// The longest id an observation takes.
const LONGEST_ID: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    version: u64,
    observations: Vec<Value>,
}

/// What happened, as the mod observed it.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    #[serde(rename = "turn.start")]
    TurnStart,
    #[serde(rename = "turn.end")]
    TurnEnd,
    #[serde(rename = "request")]
    Request,
    #[serde(rename = "tool.start")]
    ToolStart,
    #[serde(rename = "tool.end")]
    ToolEnd,
    #[serde(rename = "subagent.start")]
    SubagentStart,
    #[serde(rename = "subagent.end")]
    SubagentEnd,
}

/// The subagent an observation is of, by its id and type.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Agent {
    id: String,
    #[serde(rename = "type")]
    kind: String,
}

/// The fields of a tool's input that tell what it reads or edits.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notebook_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pattern: Option<String>,
}

/// The counters of a request or a turn, each where Claude Code reported it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tokens {
    input: Option<u64>,
    #[serde(rename = "cacheRead")]
    cache_read: Option<u64>,
    #[serde(rename = "cacheWrite")]
    cache_write: Option<u64>,
    output: Option<u64>,
}

/// One observation as the mod sends it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observed {
    id: String,
    kind: Kind,
    session: String,
    dir: String,
    at: String,
    agent: Option<Agent>,
    turn: Option<String>,
    dropped: Option<u64>,
    #[serde(rename = "droppedRequests")]
    dropped_requests: Option<u64>,
    tool: Option<String>,
    call: Option<String>,
    input: Option<Input>,
    failed: Option<bool>,
    #[serde(default, deserialize_with = "denial")]
    denied: Option<bool>,
    model: Option<String>,
    tools: Option<Vec<String>>,
    tokens: Option<Tokens>,
    #[serde(rename = "hostVersion")]
    host_version: Option<String>,
    provider: Option<String>,
}

// Earlier mods omit this field. When supplied it must be a boolean, even
// on an observation of the wrong kind.
fn denial<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<bool>, D::Error> {
    bool::deserialize(input).map(Some)
}

impl Observed {
    /// The observation placed where and when it happened, or why it is refused: an id empty or
    /// too long, a field its kind does not carry, a subagent's start or end or a tool call that
    /// does not name its agent or tool, an invalid caller or directory, or a time that is none.
    /// `digest` tells the observation from another under its id.
    fn placed(self, digest: String) -> Result<Item, String> {
        if self.id.is_empty() || self.id.len() > LONGEST_ID {
            return Err("the id is empty or too long".to_owned());
        }
        if let Some(field) = self.misplaced() {
            return Err(format!("`{field}` is no field of a {:?}", self.kind));
        }
        if let Some(why) = self.unnamed() {
            return Err(why.to_owned());
        }
        if let Some(field) = self.untelling() {
            return Err(format!("`input.{field}` tells nothing of the tool's call"));
        }
        if !Path::new(&self.dir).is_absolute() || !is_session_id(&self.session) {
            return Err("the caller or the directory is invalid".to_owned());
        }
        let at = self
            .at
            .parse::<Time>()
            .map_err(|_| format!("`at` is no time: {}", self.at))?;
        let agent = self.agent.as_ref();
        let actor = actor(
            agent.map(|agent| agent.id.as_str()),
            agent.map(|agent| agent.kind.as_str()),
        );
        let scene =
            Scene::new(&PROVIDER, &self.session, &self.dir, actor).map_err(
                |invalid| match invalid {
                    Invalid::Subagent => "the agent's id is invalid".to_owned(),
                    _ => "the caller or the directory is invalid".to_owned(),
                },
            )?;
        Ok(Item {
            observed: self,
            scene,
            at,
            digest,
        })
    }

    /// The fields it holds that its kind does not carry, by name.
    fn misplaced(&self) -> Option<&'static str> {
        let tool = self.tool.is_some() || self.call.is_some();
        let carried = |name, present: bool, allowed: bool| (present && !allowed).then_some(name);
        let kind = self.kind;
        let calls = matches!(kind, Kind::ToolStart | Kind::ToolEnd);
        let subagents = matches!(kind, Kind::SubagentStart | Kind::SubagentEnd);
        [
            carried("tool", tool, calls),
            carried("input", self.input.is_some(), kind == Kind::ToolStart),
            carried(
                "denied",
                self.denied.is_some(),
                kind == Kind::ToolEnd && (self.denied != Some(true) || self.failed == Some(true)),
            ),
            carried("failed", self.failed.is_some(), kind == Kind::ToolEnd),
            carried("tools", self.tools.is_some(), kind == Kind::Request),
            carried(
                "tokens",
                self.tokens.is_some(),
                matches!(kind, Kind::Request | Kind::TurnEnd),
            ),
            carried(
                "model",
                self.model.is_some(),
                matches!(kind, Kind::Request | Kind::SubagentStart),
            ),
            carried(
                "hostVersion",
                self.host_version.is_some(),
                kind == Kind::Request,
            ),
            carried("provider", self.provider.is_some(), kind == Kind::Request),
            carried("turn", self.turn.is_some(), !calls && !subagents),
        ]
        .into_iter()
        .flatten()
        .next()
    }

    /// Why it does not name what its kind must name: a subagent's agent and type, a call's tool.
    fn unnamed(&self) -> Option<&'static str> {
        let subagents = matches!(self.kind, Kind::SubagentStart | Kind::SubagentEnd);
        if subagents && self.agent.is_none() {
            return Some("a subagent's start or end names its agent");
        }
        if self
            .agent
            .as_ref()
            .is_some_and(|agent| agent.kind.is_empty())
        {
            return Some("the agent's type is empty");
        }
        let calls = matches!(self.kind, Kind::ToolStart | Kind::ToolEnd);
        (calls && self.tool.is_none()).then_some("a tool call names its tool")
    }

    /// A field of its input that does not tell what its tool reads, edits or runs, by name.
    fn untelling(&self) -> Option<String> {
        let telling = telling(self.tool.as_deref()?);
        let input = self.input();
        let mut fields = input.as_object()?.keys();
        fields
            .find(|field| !telling.contains(&field.as_str()))
            .cloned()
    }

    /// The fields of the tool's input it reports, as the provider reads an input.
    fn input(&self) -> Value {
        serde_json::to_value(&self.input).unwrap_or(Value::Null)
    }

    /// The request's or the turn's counters, where it reports any, each only where it does.
    fn counters(&self) -> Option<Counters> {
        self.tokens.as_ref().map(|tokens| Counters {
            input: tokens.input,
            cache_read: tokens.cache_read,
            cache_write: tokens.cache_write,
            output: tokens.output,
        })
    }

    /// What happened, as the translator hears it of the tool call or request in `scene`.
    fn moment<'a>(&'a self, scene: &Scene) -> Moment<'a> {
        let tool = Tool::new(self.tool.as_deref(), self.call.as_deref());
        match self.kind {
            Kind::TurnStart => Moment::TurnStart,
            Kind::TurnEnd => Moment::TurnEnd,
            Kind::SubagentStart => Moment::SubagentStart,
            Kind::SubagentEnd => Moment::SubagentEnd,
            Kind::ToolStart => {
                let input = self.input();
                Moment::ToolStart(tool, work(tool.name(), &input, &scene.real_dir()))
            }
            Kind::ToolEnd => Moment::ToolEnd(
                tool,
                Ended {
                    denied: self.denied == Some(true),
                    failed: self.failed,
                    shell: tool.name() == Some(SHELL),
                    // The command hooks end the runs of the checks a call made.
                    exit: None,
                },
            ),
            Kind::Request => Moment::Request(Requested {
                tools: Some(self.tools.iter().flatten().map(String::as_str).collect()),
                counters: self.counters().unwrap_or_default(),
                service: Service {
                    host_version: self.host_version.as_deref(),
                    provider: self.provider.as_deref(),
                },
                ..Requested::default()
            }),
        }
    }
}

/// One observation read and placed: where it happened, and when.
pub struct Item {
    observed: Observed,
    scene: Scene,
    at: Time,
    digest: String,
}

impl Item {
    /// The observation's id, which the mod gave it.
    pub fn id(&self) -> &str {
        &self.observed.id
    }

    /// The digest of the observation as the mod sent it, by which one sent again under the same
    /// id is told from another; it holds the observation's id, and so gives nothing of a tool's
    /// arguments away.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// The session it happened in.
    pub fn session(&self) -> &str {
        self.scene.session()
    }

    /// Whether Yard Client serves its caller, whose tree uses Loft and which waits for no request.
    pub fn is_served(&self) -> bool {
        matches!(self.scene.acts(), Acts::On(_))
    }

    /// The caller it is of: the directory, and the subagent where it is one's.
    pub fn caller(&self) -> (String, Option<String>) {
        let agent = self.observed.agent.as_ref();
        (
            self.scene.dir().to_owned(),
            agent.map(|agent| agent.id.clone()),
        )
    }

    /// How many observations the mod dropped before it, and how many of them were model requests.
    pub fn dropped(&self) -> (u64, u64) {
        let observed = &self.observed;
        let given = |count: Option<u64>| count.unwrap_or(0);
        (given(observed.dropped), given(observed.dropped_requests))
    }

    /// What it observed, as the translator hears it: never judged, at the time it was observed.
    pub fn observation(&self) -> Observation<'_> {
        let observed = &self.observed;
        Observation {
            turn: observed.turn.as_deref(),
            at: Some(self.at),
            guarded: false,
            model: observed.model.as_deref(),
            usage: observed
                .counters()
                .filter(|_| observed.kind == Kind::TurnEnd),
            ..Observation::new(&self.scene, observed.moment(&self.scene))
        }
    }
}

/// The observations `value` holds, each checked and placed, or why the whole batch is refused:
/// a version other than this `loft`'s, more observations than [`MOST`], or each observation that
/// is malformed, names an invalid caller or directory, a time that is none, an id used twice or a
/// field its kind or its tool does not carry.
pub fn read(value: Value) -> Result<Vec<Item>, Refused> {
    let batch: Batch = serde_json::from_value(value)
        .map_err(|error| format!("the batch is malformed: {error}"))?;
    if batch.version != u64::from(OBSERVATIONS) {
        return Err(Refused::Whole(format!(
            "the batch's version {} is not the observation format {OBSERVATIONS}",
            batch.version
        )));
    }
    if batch.observations.len() > MOST {
        return Err(Refused::Whole(format!(
            "a batch holds at most {MOST} observations"
        )));
    }
    let mut ids = HashSet::new();
    let mut items = Vec::new();
    let mut invalid = Vec::new();
    for (place, value) in batch.observations.into_iter().enumerate() {
        let digest = digest::json_hex(&value);
        let read = serde_json::from_value::<Observed>(value).map_err(|error| error.to_string());
        match read.and_then(|observed| observed.placed(digest)) {
            Ok(item) if ids.insert(item.id().to_owned()) => items.push(item),
            Ok(_) => invalid.push((place, "the id is used twice".to_owned())),
            Err(why) => invalid.push((place, why)),
        }
    }
    if invalid.is_empty() {
        Ok(items)
    } else {
        Err(Refused::Invalid(invalid))
    }
}
