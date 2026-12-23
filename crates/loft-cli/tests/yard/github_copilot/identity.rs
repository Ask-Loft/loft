//! Whom a hook of the Copilot runtime names: the event and the session under the one name each has in
//! such an object, the session under the provider's own host, and the main agent alone.

use serde_json::{Value, json};

use super::{but, context, prompt, refused, reply, start, untouched, with};
use crate::common::yard::Yard;
use crate::common::yard::events::merged;
use crate::yard::agents::on_request::waiting;
use crate::yard::grok_build::{kept, readers};

/// A start and a prompt of session `s2` that asks for Yard, each of which would be answered.
fn both(yard: &Yard) -> [Value; 2] {
    [start(yard, "s2"), prompt(yard, "s2", "Use Yard")]
}

#[test]
fn a_session_is_its_exact_id_under_the_provider_s_host_whatever_host_the_input_names() {
    for host in [None, Some("grok-build"), Some("claude-code")] {
        let yard = super::open();
        let session = "0a1b2c3d-0000-4000-8000-00000000000A";
        let host = host.map(|host| json!(host));
        let hook = with(
            start(&yard, session),
            &[("host", host.clone()), ("provider", host)],
        );
        let text = context(&yard, &hook);
        let caller = format!("--host github-copilot --session={session}. ");
        assert!(text.contains(&caller), "{text}");
        let mut own = json!({});
        own[format!("github-copilot~{session}")] = json!(1);
        assert_eq!(readers(&yard), own);
    }
}

#[test]
fn an_absent_or_invalid_session_is_refused_before_anything_is_read_or_written() {
    untouched(|yard| {
        let long = "s".repeat(129);
        for hook in both(yard) {
            refused(yard, &with(hook.clone(), &[("session_id", None)]));
            // The camelCase name alone is no name of it.
            let camel = [("session_id", None), ("sessionId", Some(json!("s2")))];
            refused(yard, &with(hook.clone(), &camel));
            for session in [
                json!(null),
                json!(7),
                json!(["s2"]),
                json!(""),
                json!(" s2"),
                json!("../outside"),
                json!(".hidden"),
                json!("a/b"),
                json!("a~b"),
                json!("SECRET\n"),
                json!(long),
            ] {
                refused(yard, &but(&hook, "session_id", session));
            }
        }
    });
}

#[test]
fn a_missing_or_invalid_event_name_is_refused_before_anything_is_read_or_written() {
    untouched(|yard| {
        let long = "S".repeat(65);
        for hook in both(yard) {
            let name = hook["hook_event_name"].clone();
            refused(yard, &with(hook.clone(), &[("hook_event_name", None)]));
            let camel = [("hook_event_name", None), ("hookEventName", Some(name))];
            refused(yard, &with(hook.clone(), &camel));
            for name in [
                json!(null),
                json!(3),
                json!(["SessionStart"]),
                json!(""),
                json!("SECRET event"),
                json!("SessionStart\n"),
                json!("3Start"),
                json!(long),
            ] {
                refused(yard, &but(&hook, "hook_event_name", name));
            }
        }
    });
}

#[test]
fn an_alias_that_disagrees_on_the_event_or_the_session_is_refused_and_one_that_agrees_is_not() {
    untouched(|yard| {
        for hook in both(yard) {
            for other in [
                json!("Stop"),
                json!("sessionStart"),
                json!("SECRET"),
                json!(null),
                json!(1),
            ] {
                refused(yard, &but(&hook, "hookEventName", other));
            }
            for other in [json!("s3"), json!("S2"), json!(""), json!(null), json!(2)] {
                refused(yard, &but(&hook, "sessionId", other));
            }
        }
        // An event the provider does not serve is no reason to pass over two names of it.
        let two = json!({"hook_event_name": "Stop", "hookEventName": "SessionStart"});
        refused(yard, &two);
    });
    let yard = super::open();
    let alike = [
        ("hookEventName", Some(json!("SessionStart"))),
        ("sessionId", Some(json!("s2"))),
    ];
    let text = context(&yard, &with(start(&yard, "s2"), &alike));
    assert!(text.contains("--session=s2"), "{text}");
}

#[test]
fn a_start_of_no_known_source_and_a_prompt_that_is_no_text_are_refused() {
    untouched(|yard| {
        let [start, prompt] = both(yard);
        refused(yard, &with(start.clone(), &[("source", None)]));
        for source in [
            json!(null),
            json!(1),
            json!(""),
            json!("New"),
            json!("clear"),
            json!("SECRET"),
        ] {
            refused(yard, &but(&start, "source", source));
        }
        refused(yard, &with(prompt.clone(), &[("prompt", None)]));
        for words in [json!(null), json!(1), json!(["Use Yard"]), json!({})] {
            refused(yard, &but(&prompt, "prompt", words));
        }
    });
}

/// The fields by which the runtime names a subagent, and what leaves open whose a hook is.
pub fn another() -> Vec<Value> {
    vec![
        json!({"agent_id": "child"}),
        json!({"agent_type": "explore"}),
        json!({"agent_name": "explore"}),
        json!({"parent_agent_id": "s2"}),
        json!({"agent_id": "child", "agent_type": "explore", "parent_agent_id": "main"}),
        json!({"agentId": "child"}),
        json!({"agentType": "explore"}),
        json!({"agentName": "explore"}),
        json!({"parentAgentId": "s2"}),
        json!({"agent_id": null}),
        json!({"agent_id": ""}),
        json!({"agent_id": 3}),
        json!({"agent_id": "s2"}),
        json!({"agent_id": "one", "agentId": "other"}),
    ]
}

#[test]
fn a_subagent_or_an_ambiguous_actor_gets_no_context_and_marks_nothing_read() {
    untouched(|yard| {
        for fields in another() {
            for hook in both(yard) {
                let hook = merged(hook, &fields);
                assert_eq!(reply(yard, &hook), json!({}), "{hook}");
            }
        }
    });
}

#[test]
fn a_subagent_or_an_ambiguous_actor_asks_for_nothing_and_is_not_told_that_yard_waits() {
    let yard = waiting(super::open());
    let before = kept(&yard);
    for fields in another() {
        for hook in both(&yard) {
            let hook = merged(hook, &fields);
            assert_eq!(reply(&yard, &hook), json!({}), "{hook}");
        }
        assert_eq!(kept(&yard), before, "{fields}");
    }
    // The main agent's own prompt does ask.
    let text = context(&yard, &prompt(&yard, "s2", "Use Yard"));
    assert!(text.contains("Yard Log is open"), "{text}");
}
