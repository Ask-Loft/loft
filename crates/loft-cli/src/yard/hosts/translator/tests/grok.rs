//! Grok Build's two local clients among the conformance hosts: the Agents Window's own words and
//! the Terminal UI's for what happens to a session's main agent, and the scenario every host's
//! tool calls are held to alike. Neither client's stop is judged, and an edit of either names one
//! file, so the scenarios of a turn held open and of an edit of several files are not theirs.

use serde_json::{Value, json};

use super::hosts::{At, Happens, Host};
use super::world::World;
use super::{CODE, SESSION, SPEC, judgments, replies, shared};
use crate::yard::hosts::grok_build;

/// Every host whose tool calls the guards judge, those whose stop no guard holds last.
const JUDGED: [Host; 6] = [
    Host::Codex,
    Host::Parley,
    Host::Claude,
    Host::GrokBuild,
    Host::GrokTerminal,
    Host::Copilot,
];

/// The Agents Window's words for what `happens`.
pub fn window(at: At, happens: Happens) -> Value {
    let (event, more) = match happens {
        Happens::SessionStarts => ("sessionStart", json!({"is_background_agent": false})),
        Happens::SessionEnds => ("sessionEnd", json!({"is_background_agent": false})),
        Happens::Prompt(words) => ("beforeSubmitPrompt", json!({ "prompt": words })),
        Happens::TurnEnds | Happens::Interrupted => ("stop", json!({})),
        Happens::SubagentStarts => ("subagentStart", json!({})),
        Happens::SubagentEnds => ("subagentStop", json!({})),
        Happens::Runs(call, line) => (
            "preToolUse",
            json!({"tool_name": "Shell", "tool_use_id": call, "tool_input": {"command": line}}),
        ),
        Happens::Edits(call, paths) => (
            "preToolUse",
            json!({"tool_name": "Write", "tool_use_id": call,
                "tool_input": {"file_path": paths[0]}}),
        ),
        Happens::Ends(call, failed, gave) => (
            if failed == Some(true) {
                "postToolUseFailure"
            } else {
                "postToolUse"
            },
            json!({"tool_name": "Shell", "tool_use_id": call, "error_message": gave,
                "tool_output": json!({"output": gave, "exitCode": 0}).to_string()}),
        ),
        Happens::Edited(call) => (
            "postToolUse",
            json!({"tool_name": "Write", "tool_use_id": call, "tool_output": "{}"}),
        ),
        Happens::Requested(..) => ("afterAgentResponse", json!({})),
    };
    let mut hook = json!({
        "hook_event_name": event,
        "conversation_id": at.session,
        "session_id": at.session,
        "generation_id": at.turn,
        "workspace_roots": [at.dir],
    });
    if let Some((id, _)) = at.subagent {
        hook["subagent_id"] = json!(id);
    }
    super::hosts::merged(hook, more)
}

/// The Terminal UI's words for what `happens`.
pub fn terminal(at: At, happens: Happens) -> Value {
    let (event, more) = match happens {
        Happens::SessionStarts => ("session_start", json!({"source": "new"})),
        Happens::SessionEnds => ("session_end", json!({})),
        Happens::Prompt(words) => (
            "user_prompt_submit",
            json!({"prompt": words, "promptId": at.turn}),
        ),
        Happens::TurnEnds => ("stop", json!({"promptId": at.turn, "reason": "end_turn"})),
        Happens::Interrupted => ("stop_failure", json!({ "promptId": at.turn })),
        Happens::SubagentStarts => ("subagent_start", json!({})),
        Happens::SubagentEnds => ("subagent_stop", json!({})),
        Happens::Runs(call, line) => (
            "pre_tool_use",
            json!({"toolName": "run_terminal_command", "toolUseId": call,
                "toolInput": {"command": line}}),
        ),
        Happens::Edits(call, paths) => (
            "pre_tool_use",
            json!({"toolName": "search_replace", "toolUseId": call,
                "toolInput": {"file_path": paths[0]}}),
        ),
        Happens::Ends(call, failed, gave) => (
            "post_tool_use",
            json!({"toolName": "run_terminal_command", "toolUseId": call,
                "toolResult": {"output": gave, "exit_code": failed.map(i32::from)}}),
        ),
        Happens::Edited(call) => (
            "post_tool_use",
            json!({"toolName": "search_replace", "toolUseId": call, "toolResult": "done"}),
        ),
        Happens::Requested(..) => ("notification", json!({})),
    };
    let mut hook = json!({
        "hookEventName": event,
        "sessionId": at.session,
        "cwd": at.dir,
        "workspaceRoot": at.dir,
    });
    if let Some((id, _)) = at.subagent {
        hook["subagentId"] = json!(id);
    }
    super::hosts::merged(hook, more)
}

/// What the client that sends `hook` is answered with.
pub fn answered(hook: &Value) -> Result<Value, String> {
    grok_build::answer(hook.as_object().unwrap(), 7411).map_err(str::to_owned)
}

/// The breaches of a session with their responses, whether each of its hooks stopped what it
/// began, and every event it came to.
type Came = (Vec<(String, String)>, Vec<bool>, Vec<Value>);

/// What a session that breaks the rules of an edit and of a commit comes to at `level`.
fn calls(host: Host, level: &str) -> Came {
    let world = World::new().working(host, SESSION, "build").staged(level);
    let happens = [
        Happens::SessionStarts,
        Happens::Prompt("Go on"),
        Happens::Edits("call-one", &[CODE]),
        Happens::Edited("call-one"),
        Happens::Runs("call-two", "git commit -m both"),
        // This edit moves the agent to `spec`, which only its waiting events tell.
        Happens::Edits("call-three", &[SPEC]),
        Happens::Edits("call-four", &[CODE]),
        Happens::Runs("call-five", "git commit -m both"),
        Happens::Runs("call-six", "loft check && cat spec/a.yaml src/b.rs"),
        Happens::Ends("call-six", Some(true), "no"),
    ];
    let replies = replies(&world, host, &happens);
    let stopped = replies.iter().map(|reply| host.stops(reply)).collect();
    let mut events = world.events(host, SESSION);
    events.retain(|event| event["kind"] != "request");
    let judged = judgments(&events).into_iter();
    let judged = judged.map(|(rule, response)| (rule.to_owned(), response.to_owned()));
    let judged = judged.collect();
    let mut events = shared(&events);
    // Each has an id of its own only where its adapter gives one, and a Terminal UI edit says
    // nothing of whether it failed.
    for event in &mut events {
        event.as_object_mut().unwrap().remove("eventId");
        // The one turn, by the name each host gives it.
        if host == Host::Copilot && event["turn"] == super::copilot::time("turn-one") {
            event["turn"] = json!("turn-one");
        }
        if event["call"] == "call-one" {
            event.as_object_mut().unwrap().remove("failed");
        }
    }
    (judged, stopped, events)
}

#[test]
fn an_edit_and_a_commit_are_judged_alike_at_each_level_whichever_host_makes_them() {
    for (level, response) in [
        ("enforce", "refused"),
        ("warn", "told"),
        ("record", "recorded"),
    ] {
        let [codex, others @ ..] = JUDGED.map(|host| (host, calls(host, level)));
        let (_, (judged, stopped, events)) = codex;
        let rules = [
            "spec-and-code-in-one-commit",
            "code-in-spec",
            "spec-and-code-in-one-commit",
        ];
        let rules = rules.map(|rule| (rule.to_owned(), response.to_owned()));
        let mut expected = rules.to_vec();
        if judged.len() > rules.len() {
            // The first edit of code with no approved plan is warned of once, at every level.
            assert_eq!(judged[0].0, "build-without-approved-plan");
            expected.insert(0, judged[0].clone());
        }
        assert_eq!(judged, expected, "at {level}");
        let held = level == "enforce";
        let denied = [4, 6, 7].map(|at| stopped[at]);
        assert_eq!(denied, [held; 3], "at {level}");
        assert_eq!(
            stopped.iter().filter(|stopped| **stopped).count(),
            if held { 3 } else { 0 }
        );
        for (host, (its_judged, its_stopped, its_events)) in others {
            assert_eq!(its_judged, judged, "{host:?} at {level}");
            assert_eq!(its_stopped, stopped, "{host:?} at {level}");
            // Claude Code tells of the end of a denied call only through its mod.
            if host != Host::Claude {
                assert_eq!(its_events, events, "{host:?} at {level}");
            }
        }
    }
}

#[test]
fn each_host_reports_a_scripts_class_and_matches_its_end_without_keeping_its_arguments() {
    for host in JUDGED {
        let world = World::new().working(host, SESSION, "build");
        let calls = [
            Happens::SessionStarts,
            Happens::Prompt("Go on"),
            Happens::Runs("script", "python3 -c 'print(42)' && cargo fmt"),
            Happens::Ends("script", Some(false), ""),
            Happens::Runs("output", "cat > PRIVATE-file"),
            Happens::Ends("output", Some(false), ""),
        ];
        replies(&world, host, &calls);
        let events = world.events(host, SESSION);
        for (call, work) in [("script", "compare"), ("output", "write")] {
            let pair: Vec<_> = events.iter().filter(|e| e["call"] == call).collect();
            assert_eq!(pair.len(), 2, "{host:?}: {events:?}");
            assert_eq!(pair[0]["shellWork"], work);
            assert_eq!(pair[1]["kind"], "tool.end");
        }
        assert!(!world.kept(host, SESSION).to_string().contains("PRIVATE"));
    }
}
