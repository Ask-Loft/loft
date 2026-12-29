//! The event a moment of an agent makes: its kind, and what the observation adds to it.

use serde_json::{Map, Value, json};
use yardlog::Agent;

use super::observation::{Group, Moment, Observation, Tool};
use crate::yard::session::event::names_spec;

/// The kind of the event `moment` of `agent` makes, where it makes one.
pub(super) fn kind(moment: &Moment, agent: &Agent) -> Option<&'static str> {
    Some(match moment {
        Moment::TurnStart => "turn.start",
        Moment::TurnEnd | Moment::TurnInterrupted => "turn.end",
        Moment::SubagentStart if !agent.is_main() => "subagent.start",
        Moment::SubagentEnd if !agent.is_main() => "subagent.end",
        Moment::Compaction => "compaction",
        Moment::ToolStart(..) => "tool.start",
        Moment::ToolEnd(..) => "tool.end",
        Moment::Request(_) => "request",
        _ => return None,
    })
}

/// `event` with what `observation` adds to it: a tool call's tool and id and, for a start, what
/// it `consulted` or, for an end, whether it failed, none for a call the host does not name
/// whole; a request's id, tools, tokens and service; the usage reported of a turn as it ends, which its
/// requests already count; and the model a subagent's start or a request names.
pub(super) fn detailed(
    mut event: Value,
    observation: &Observation,
    consulted: &Map<String, Value>,
) -> Option<Value> {
    let moment = &observation.moment;
    let modeled = matches!(moment, Moment::SubagentStart | Moment::Request(_));
    if let (true, Some(model)) = (modeled, observation.model) {
        event["model"] = json!(model);
    }
    match moment {
        Moment::ToolStart(tool, _) => {
            named(&mut event, *tool)?;
            for (name, value) in consulted {
                event[name] = value.clone();
            }
        }
        Moment::ToolEnd(tool, ended) => {
            named(&mut event, *tool)?;
            if ended.denied {
                event["denied"] = json!(true);
            }
            if let Some(failed) = ended.failed {
                event["failed"] = json!(failed);
            }
        }
        Moment::Request(made) => {
            for (name, said) in [
                ("eventId", made.id.map(|id| json!(id))),
                ("tools", made.tools.as_ref().map(|tools| json!(tools))),
                ("group", made.group.map(Group::event)),
                (
                    "hostVersion",
                    made.service.host_version.map(|said| json!(said)),
                ),
                ("provider", made.service.provider.map(|said| json!(said))),
            ] {
                if let Some(said) = said {
                    event[name] = said;
                }
            }
            event["tokens"] = observation.scene.provider.tokens(&made.counters);
        }
        Moment::TurnEnd => {
            if let Some(usage) = &observation.usage {
                event["tokens"] = observation.scene.provider.tokens(usage);
            }
        }
        _ => {}
    }
    Some(event)
}

/// Gives a tool call's `event` its tool and its id.
pub(super) fn named(event: &mut Value, tool: Tool) -> Option<()> {
    event["tool"] = json!(tool.name()?);
    event["call"] = json!(tool.call()?);
    Some(())
}

/// Whether what a tool call's start `consulted` names an edit under `spec/`.
pub(super) fn edits_spec(consulted: &Map<String, Value>) -> bool {
    consulted.get("edits").is_some_and(names_spec)
}
