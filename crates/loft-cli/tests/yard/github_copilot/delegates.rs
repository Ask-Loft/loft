//! T3 Code's delegates at the boundary of the Copilot runtime: a call of `delegate_task` in one of its
//! sessions is a launch, and the first prompt of one that an agent launched links it, beside the turns,
//! calls and requests the session tells of. The hooks of such a call name its tool and give its input as
//! Copilot CLI 1.0.129 does before and after the call.

use serde_json::{Value, json};

use super::activity::usage::store::Store;
use super::native::{CLIENTS, Client, all, refusal, time, waiting};
use super::{HOST, but, context, open, prompt, reply};
use crate::common::stderr;
use crate::common::yard::Yard;
use crate::common::yard::events::{merged, tokens};
use crate::yard::agents::delegates::{Host, TASK, claude_launches, delegates, launches, sent};
use crate::yard::agents::on_request::{asks, on_request, waits};
use crate::yard::assembly::started_with;
use crate::yard::grok_build::native::Tool;
use crate::yard::grok_build::{stopped, told};

/// The runtime's name for `delegate_task` of T3 Code's server, `t3-code`.
const TOOL: &str = "t3-code-delegate_task";

/// `hook`, of any tool, as one of the call that launches a child with [`TASK`].
fn launching(hook: Value) -> Value {
    let input = json!({"task": TASK, "role": "review"});
    merged(hook, &json!({"tool_name": TOOL, "tool_input": input}))
}

/// The call `call` of session `s2`, about to launch a child.
fn begins(yard: &Yard, client: Client, call: &str) -> Value {
    launching(client.begins(yard, "s2", call, Tool::Searches("")))
}

fn failed(yard: &Yard, client: Client, call: &str) -> Value {
    launching(client.failed(yard, "s2", call, Tool::Searches("")))
}

fn link(yard: &Yard) -> Value {
    delegates(yard)["links"][format!("{HOST}~s2")].clone()
}

#[test]
fn a_call_is_one_launch_however_often_it_is_told_of_and_none_once_it_failed() {
    for client in CLIENTS {
        let yard = open();
        let begins = begins(&yard, client, "one");
        all(&yard, &[client.prompt(&yard, "s2", 1, "Go on")]);
        all(&yard, &[begins.clone(), begins.clone()]);
        let kept = launches(&yard);
        assert_eq!(kept.len(), 1, "{client:?}: {kept:?}");
        assert_eq!(
            kept[0]["launcher"],
            json!({"host": HOST, "session": "s2"}),
            "{client:?}"
        );
        assert_eq!(kept[0]["role"], "review");
        assert!(!delegates(&yard).to_string().contains("shelf"));
        all(&yard, &[failed(&yard, client, "one")]);
        assert!(launches(&yard).is_empty(), "{client:?}");
        // Its start told of again, late, launches nothing.
        all(&yard, &[begins]);
        assert!(launches(&yard).is_empty(), "{client:?}");
        let whole = ["turn.start", "tool.start one", "tool.end one"];
        let events = waiting(&yard);
        assert_eq!(told(&events), whole, "{client:?}");
        // The events name the tool as the runtime does.
        assert!(events[1..].iter().all(|event| event["tool"] == TOOL));
    }
}

#[test]
fn a_call_of_a_tool_whose_name_only_resembles_the_runtime_s_is_no_launch() {
    let yard = open();
    let client = CLIENTS[0];
    for name in [
        "t3-code-spawn-delegate_task",
        "t3-code-spawn_delegate_task",
        "other-t3-code-delegate_task",
        "other-delegate_task",
        "t3-code-delegate_task-again",
        "T3-code-delegate_task",
    ] {
        let call = begins(&yard, client, name);
        all(&yard, &[but(&call, "tool_name", name)]);
        assert_eq!(delegates(&yard), json!(null), "{name}");
    }
}

#[test]
fn a_call_that_is_refused_or_made_while_yard_client_waits_is_no_launch() {
    let client = CLIENTS[0];
    let yard = started_with(Yard::with_spec());
    stopped(&yard);
    let paused = yard.run(&["assembly", "pause", "--session", "s1"]);
    assert!(paused.status.success(), "{}", stderr(&paused));
    refusal(&reply(&yard, &begins(&yard, client, "one")));
    assert_eq!(launches(&yard), Vec::<Value>::new());
    let yard = on_request(open());
    all(&yard, &[begins(&yard, client, "one")]);
    assert_eq!(delegates(&yard), json!(null));
}

#[test]
fn a_child_is_linked_by_its_first_prompt_alone_and_its_turns_and_requests_count_as_before() {
    for client in CLIENTS {
        let yard = super::activity::usage::open();
        let store = Store::new(&yard);
        claude_launches(&yard, "call-1");
        let first = client.prompt(&yard, "s2", 1, &sent(TASK));
        all(&yard, std::slice::from_ref(&first));
        let linked = link(&yard);
        assert_eq!(linked["launcher"], Host::Claude.main("s1"), "{client:?}");
        assert_eq!(linked["role"], "review");
        store.made(0, &time(2), [107, 33, 0, 19]);
        let stop = |at| but(&client.stop(&yard, "s2"), "timestamp", time(at));
        all(&yard, &[stop(3)]);
        // The same task again waits for a child of its own.
        claude_launches(&yard, "call-2");
        let next = client.prompt(&yard, "s2", 4, &sent(TASK));
        all(&yard, &[next, first]);
        store.made(1, &time(5), [7, 0, 0, 1]);
        all(&yard, &[stop(6)]);
        assert_eq!(link(&yard), linked, "{client:?}");
        assert_eq!(launches(&yard).len(), 1, "{client:?}");
        let events = waiting(&yard);
        let turn = ["turn.start", "request", "turn.end"];
        assert_eq!(told(&events), [turn, turn].concat(), "{client:?}");
        for (at, second, took) in [(1, 1, [74, 33, 0, 19]), (4, 4, [7, 0, 0, 1])] {
            let [input, read, write, output] = took;
            assert_eq!(events[at]["turn"], time(second));
            assert_eq!(events[at]["tokens"], tokens(input, read, write, output));
        }
    }
}

#[test]
fn a_later_prompt_that_holds_a_launch_s_task_leaves_a_session_a_person_opened_as_it_was() {
    let yard = open();
    claude_launches(&yard, "call-1");
    let client = CLIENTS[0];
    for (at, words) in [(1, "Fix the shelf."), (2, &sent(TASK))] {
        all(&yard, &[client.prompt(&yard, "s2", at, words)]);
    }
    assert_eq!(link(&yard), json!(null));
    assert_eq!(launches(&yard).len(), 1);
}

#[test]
fn a_child_of_a_served_session_is_briefed_by_its_first_prompt_where_yard_client_waits() {
    let yard = on_request(Yard::new());
    stopped(&yard);
    let child = prompt(&yard, "s2", &sent(TASK));
    // With no launch to hold its task, the line that an agent sent it alone serves nothing.
    assert_eq!(reply(&yard, &child), json!({}));
    assert_eq!(delegates(&yard), json!(null));
    asks(&yard, "s1");
    claude_launches(&yard, "call-1");
    let told = context(&yard, &child);
    assert!(
        told.contains("--host github-copilot --session=s2"),
        "{told}"
    );
    assert!(!told.contains("waits in this repository"), "{told}");
    assert_eq!(link(&yard)["launcher"], Host::Claude.main("s1"));
    assert!(waits(&yard, "other"), "every other session waits on");
}
