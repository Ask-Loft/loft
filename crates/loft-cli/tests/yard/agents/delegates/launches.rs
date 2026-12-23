//! A call of T3 Code's `delegate_task`, kept as a launch before the call runs.

use serde_json::{Value, json};

use super::{HOSTS, Host, TASK, delegates, launches, link, sent};
use crate::common::stderr;
use crate::common::yard::claude::{denied, input};
use crate::common::yard::events::{dir, merged, open};
use crate::common::yard::{ASK, Yard};
use crate::yard::agents::on_request::on_request;
use crate::yard::assembly::started_with;
use crate::yard::codex::event as codex_event;
use crate::yard::grok_build::native::Client;
use crate::yard::grok_build::stopped;

/// No launch.
const NONE: [Value; 0] = [];

/// A repository with an open Yard Log, whose person stopped the page server.
fn repository() -> Yard {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    stopped(&yard);
    yard
}

#[test]
fn a_call_in_each_host_is_kept_as_a_launch_with_its_launcher_directory_and_role() {
    for host in HOSTS {
        let yard = repository();
        host.hears(&yard, &host.starts(&yard, "s1"));
        host.hears(&yard, &host.launches(&yard, "s1", "call-1", TASK));
        let kept = launches(&yard);
        assert_eq!(kept.len(), 1, "{host:?}: {kept:?}");
        assert_eq!(kept[0]["launcher"], host.main("s1"), "{host:?}");
        assert_eq!(kept[0]["dir"], dir(&yard), "{host:?}");
        assert_eq!(kept[0]["role"], "review", "{host:?}");
        let text = delegates(&yard).to_string();
        assert!(!text.contains("shelf"), "{host:?}: {text}");
    }
}

#[test]
fn a_launch_of_a_subagent_names_the_subagent() {
    let yard = repository();
    let of = |mut hook: Value| {
        hook["agent_id"] = json!("a1");
        hook["agent_type"] = json!("Plan");
        hook
    };
    for host in [Host::Claude, Host::Codex] {
        host.hears(&yard, &of(host.launches(&yard, "s1", "call-1", TASK)));
        let kept = launches(&yard).pop().unwrap();
        let named = merged(
            host.main("s1"),
            &json!({"agent": "a1", "agentType": "Plan"}),
        );
        assert_eq!(kept["launcher"], named);
    }
}

#[test]
fn a_codex_call_that_names_no_agent_while_a_subagent_runs_is_its_main_agent_s_launch() {
    let yard = repository();
    let mut started = codex_event(&yard, "SubagentStart");
    started["agent_id"] = json!("a1");
    started["agent_type"] = json!("worker");
    Host::Codex.hears(&yard, &started);
    let call = Host::Codex.launches(&yard, "codex-session", "call-1", TASK);
    Host::Codex.hears(&yard, &call);
    let kept = launches(&yard);
    assert_eq!(kept[0]["launcher"], Host::Codex.main("codex-session"));
}

#[test]
fn a_call_in_a_waiting_session_or_a_tree_that_uses_no_loft_keeps_no_launch() {
    for host in HOSTS {
        let waiting = on_request(Yard::new());
        stopped(&waiting);
        let unused = Yard::new();
        stopped(&unused);
        for yard in [&waiting, &unused] {
            host.hears(yard, &host.starts(yard, "s1"));
            host.hears(yard, &host.launches(yard, "s1", "call-1", TASK));
            assert_eq!(delegates(yard), json!(null), "{host:?}");
        }
    }
}

#[test]
fn a_call_that_a_paused_assembly_refuses_keeps_no_launch() {
    let yard = started_with(Yard::with_spec());
    stopped(&yard);
    let call = Host::Claude.launches(&yard, "s1", "call-1", TASK);
    let paused = yard.run(&["assembly", "pause", "--session", "s1"]);
    assert!(paused.status.success(), "{}", stderr(&paused));
    let answered = json!({ "hookOutput": Host::Claude.hears(&yard, &call) });
    assert!(denied(&answered).is_some(), "{answered}");
    assert_eq!(launches(&yard), NONE);
    let resumed = yard.run(&["assembly", "resume", "--session", "s1"]);
    assert!(resumed.status.success(), "{}", stderr(&resumed));
    Host::Claude.hears(&yard, &call);
    assert_eq!(launches(&yard).len(), 1);
}

#[test]
fn a_call_that_failed_has_its_launch_forgotten_so_that_no_later_session_is_linked_to_it() {
    let failing = |host: Host, yard: &Yard| match host {
        Host::Claude => merged(
            input(yard, "PostToolUseFailure", "s1"),
            &json!({"tool_name": host.tool(), "tool_use_id": "call-1"}),
        ),
        Host::Codex => merged(
            codex_event(yard, "PostToolUse"),
            &json!({"session_id": "s1", "tool_name": host.tool(), "tool_use_id": "call-1",
                "tool_response": {"isError": true}}),
        ),
        Host::Grok(client) => {
            let searched = crate::yard::grok_build::native::Tool::Searches("");
            let ended = client.ends(yard, "s1", "call-1", searched, true);
            host.renamed(client, ended, &json!({}))
        }
    };
    for host in HOSTS {
        let yard = repository();
        host.hears(&yard, &host.starts(&yard, "s1"));
        host.hears(&yard, &host.launches(&yard, "s1", "call-1", TASK));
        assert_eq!(launches(&yard).len(), 1, "{host:?}");
        host.hears(&yard, &failing(host, &yard));
        assert!(launches(&yard).is_empty(), "{host:?}");
        Host::Claude.begins(&yard, "child", &sent(TASK));
        assert_eq!(link(&yard, Host::Claude, "child")["launcher"], "unknown");
    }
}

#[test]
fn the_end_the_loft_mod_observes_of_a_call_claude_code_denied_forgets_its_launch() {
    let (yard, _served) = open();
    let call = Host::Claude.launches(&yard, "s1", "call-1", TASK);
    Host::Claude.hears(&yard, &call);
    assert_eq!(launches(&yard).len(), 1);
    let batch = json!({"version": 1, "observations": [{
        "id": "o1", "kind": "tool.end", "session": "s1", "dir": dir(&yard),
        "at": "2026-01-01T10:00:07Z", "tool": Host::Claude.tool(), "call": "call-1", "failed": true,
    }]});
    let output = yard.run_with(&["claude", "hook", "--observations"], &batch.to_string());
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(launches(&yard), NONE);
}

#[test]
fn a_grok_build_call_is_read_though_its_arguments_stand_within_its_input() {
    let yard = repository();
    let host = Host::Grok(Client::Window);
    host.hears(&yard, &host.starts(&yard, "s1"));
    let within = json!({"toolName": "delegate_task", "arguments": {"task": TASK}});
    host.hears(
        &yard,
        &host.calls(&yard, "s1", "call-1", &json!(within.to_string())),
    );
    assert_eq!(launches(&yard).len(), 1);
}

#[test]
fn a_task_that_grok_build_cut_short_is_kept_as_no_launch() {
    for client in [Client::Window, Client::Terminal] {
        let (yard, host) = (Yard::new(), Host::Grok(client));
        yard.write("s0", ASK, &[]);
        stopped(&yard);
        host.hears(&yard, &host.starts(&yard, "s1"));
        let mut cut = host.launches(&yard, "s1", "call-1", "Read the shelf [truncated]");
        cut["toolInputTruncated"] = json!(true);
        host.hears(&yard, &cut);
        assert!(launches(&yard).is_empty(), "{client:?}");
    }
}
