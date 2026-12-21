//! The scenarios of a session's start, which every host is held to alike, Grok Build's Agents
//! Window and the invented Parley among them: the same briefing of the same Yard Log, each for its
//! own caller, nothing where the tree does not use Loft, and nothing for a caller that is none.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::actor::identity::session_key;

use super::hosts::{At, Happens, Host, STARTING};
use super::world::World;
use super::{SESSION, at, replies};
use crate::yard::hosts::grok_build;

/// The Agents Window's own words for what `happens`, with the prompt or the arguments it would
/// send: only a session's start is one its hook serves.
pub fn hook(at: At, happens: Happens) -> Value {
    let (event, more) = match happens {
        Happens::SessionStarts => ("sessionStart", Value::Null),
        Happens::SessionEnds => ("sessionEnd", Value::Null),
        Happens::Prompt(words) => ("beforeSubmitPrompt", json!(words)),
        Happens::TurnEnds | Happens::Interrupted => ("stop", Value::Null),
        Happens::SubagentStarts => ("subagentStart", Value::Null),
        Happens::SubagentEnds => ("subagentStop", Value::Null),
        Happens::Runs(_, line) => ("beforeShellExecution", json!(line)),
        Happens::Edits(_, paths) => ("preToolUse", json!(paths)),
        Happens::Ends(_, _, gave) => ("afterShellExecution", json!(gave)),
        Happens::Edited(_) => ("afterFileEdit", Value::Null),
        Happens::Requested(..) => ("afterAgentResponse", Value::Null),
    };
    let mut hook = json!({
        "hook_event_name": event,
        "conversation_id": at.session,
        "session_id": at.session,
        "workspace_roots": [at.dir],
        "is_background_agent": false,
        "detail": more,
    });
    if let Some((id, _)) = at.subagent {
        hook["subagent_id"] = json!(id);
    }
    hook
}

/// What the Agents Window's `hook` is answered with.
pub fn answered(hook: &Value) -> Result<Value, String> {
    grok_build::answer(hook.as_object().unwrap(), 7411).map_err(str::to_owned)
}

/// The lines every host's context of a start opens with: the briefing, up to what it says was
/// answered since the caller last read, with nothing of the world's own directory.
fn briefing(world: &World, context: &str) -> String {
    let context = context.replace(&world.tree().display().to_string(), "TREE");
    let end = context.find("revision 0, which you last read.");
    let end = end.unwrap_or_else(|| panic!("{context}"));
    context[..end].to_owned()
}

#[test]
fn each_host_s_start_gives_the_one_briefing_of_its_own_caller_and_marks_it_read() {
    let briefings = STARTING.map(|host| {
        let world = World::new().working(host, SESSION, "build");
        let reply = &replies(&world, host, &[Happens::SessionStarts])[0];
        let context = host
            .context(reply)
            .unwrap_or_else(|| panic!("{host:?}: {reply}"));
        assert!(context.contains("Your working stage: `build`"), "{context}");
        let read = fs::read(world.machine().join("last-read.json")).unwrap();
        let read: Value = serde_json::from_slice(&read).unwrap();
        let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
        let mut marked = json!({});
        marked[session_key(host.name(), SESSION)] = json!(1);
        assert_eq!(logs, [&marked], "{host:?}");
        briefing(&world, context)
    });
    for briefing in &briefings {
        assert_eq!(briefing, &briefings[1], "Parley's");
    }
}

#[test]
fn hosts_that_share_a_session_id_are_each_briefed_as_their_own_caller_with_a_revision_of_their_own()
{
    let stage = |host: Host| format!("work-in-{}", host.name());
    let world = STARTING.into_iter().fold(World::new(), |world, host| {
        world.working(host, SESSION, &stage(host))
    });
    let mut readers = json!({});
    for host in STARTING {
        let reply = &replies(&world, host, &[Happens::SessionStarts])[0];
        let context = host.context(reply).unwrap();
        for other in STARTING {
            let named = format!("Your working stage: `{}`", stage(other));
            let own = other == host;
            assert_eq!(context.contains(&named), own, "{host:?}: {context}");
        }
        // Each briefing is recorded as its own caller's last read, at the one Yard Log's revision,
        // which each host's stage raised by one, and as no other caller's.
        readers[session_key(host.name(), SESSION)] = json!(STARTING.len());
        let read = fs::read(world.machine().join("last-read.json")).unwrap();
        let read: Value = serde_json::from_slice(&read).unwrap();
        let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
        assert_eq!(logs, [&readers], "{host:?}: {read}");
    }
    assert_eq!(readers.as_object().unwrap().len(), STARTING.len());
}

#[test]
fn a_start_in_a_tree_that_does_not_use_loft_gives_no_host_s_agent_context_and_keeps_nothing() {
    for host in STARTING {
        let outside = World::outside_loft();
        let reply = &replies(&outside, host, &[Happens::SessionStarts])[0];
        assert_eq!(host.context(reply), None, "{host:?}: {reply}");
        assert!(outside.events(host, SESSION).is_empty(), "{host:?}");
        // The scenarios' own harness, not `loft`, keeps a file for Claude Code's two paths.
        assert_eq!(outside.machine().exists(), host == Host::Claude, "{host:?}");
        assert!(!outside.machine().join("last-read.json").exists());
    }
}

#[test]
fn a_start_by_no_valid_caller_or_in_a_relative_directory_is_refused_by_every_host() {
    for host in STARTING {
        let world = World::new();
        let tree = world.tree();
        let valid = at(&tree);
        let session = |session| At { session, ..valid };
        let relative = At {
            dir: Path::new("src"),
            ..valid
        };
        let hooks = [session(""), session("../outside"), relative];
        let hooks = hooks.map(|at| host.hook(at, Happens::SessionStarts));
        for answer in world.hooks(host, &hooks) {
            assert!(answer["error"].is_string(), "{host:?}: {answer}");
        }
        assert!(!world.machine().exists(), "{host:?}");
    }
}

#[test]
fn what_grok_build_reports_beside_a_start_comes_to_no_context_no_activity_and_no_judgment() {
    let host = Host::GrokBuild;
    let world = World::new().working(host, SESSION, "build");
    let happens = [
        Happens::Prompt("SECRET"),
        Happens::Edits("call-one", &super::BOTH),
        Happens::Runs("call-two", "git commit -m SECRET"),
        Happens::Ends("call-two", Some(true), "SECRET"),
        Happens::TurnEnds,
        Happens::SessionEnds,
    ];
    for reply in replies(&world, host, &happens) {
        assert_eq!(reply, json!({}));
    }
    assert!(world.kept(host, SESSION).is_null());
    assert!(!world.machine().join("last-read.json").exists());
    assert!(!world.machine().join("events").exists());
}
