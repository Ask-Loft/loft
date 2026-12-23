//! The session of a T3 delegate, linked by its first prompt to the agent that launched it.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{HOSTS, Host, TASK, delegates, launches, link, linked, sent};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::context;
use crate::common::yard::events::{dir, open, post};
use crate::common::yard::{ASK, Yard, document};
use crate::yard::agents::on_request::{asks, on_request, start, waits};
use crate::yard::grok_build::native::Client;
use crate::yard::grok_build::stopped;

/// A repository in which `host`'s session `s1` launched a child with [`TASK`].
fn launched(host: Host) -> Yard {
    let yard = Yard::new();
    yard.write("s0", ASK, &[]);
    stopped(&yard);
    host.hears(&yard, &host.starts(&yard, "s1"));
    host.hears(&yard, &host.launches(&yard, "s1", "call-1", TASK));
    yard
}

#[test]
fn a_child_in_any_host_is_linked_to_its_launcher_in_any_host() {
    for launcher in HOSTS {
        for child in HOSTS {
            let yard = launched(launcher);
            child.begins(&yard, "child", &sent(TASK));
            let linked = link(&yard, child, "child");
            assert_eq!(
                linked["launcher"],
                launcher.main("s1"),
                "{launcher:?} {child:?}"
            );
            assert_eq!(linked["role"], "review");
            assert_eq!(linked["dir"], dir(&yard));
            assert!(launches(&yard).is_empty(), "the launch links another");
        }
    }
}

#[test]
fn a_child_that_starts_in_plan_mode_is_linked_as_any_other() {
    let yard = launched(Host::Codex);
    for child in [Host::Claude, Host::Codex] {
        Host::Codex.hears(&yard, &Host::Codex.launches(&yard, "s1", "call-2", TASK));
        for mut hook in [
            child.starts(&yard, "child"),
            child.prompts(&yard, "child", "t1", &sent(TASK)),
        ] {
            hook["permission_mode"] = json!("plan");
            child.hears(&yard, &hook);
        }
        assert_eq!(
            link(&yard, child, "child")["launcher"],
            Host::Codex.main("s1")
        );
    }
}

#[test]
fn a_later_prompt_with_a_sender_line_leaves_a_session_a_person_opened_as_it_was() {
    for host in HOSTS {
        let yard = launched(Host::Codex);
        host.begins(&yard, "child", "Fix the shelf.");
        host.hears(&yard, &host.prompts(&yard, "child", "t2", &sent(TASK)));
        assert_eq!(link(&yard, host, "child"), json!(null), "{host:?}");
        assert_eq!(launches(&yard).len(), 1, "{host:?}");
    }
}

#[test]
fn a_link_stays_through_later_prompts_whoever_sends_them() {
    for host in HOSTS {
        let yard = launched(Host::Codex);
        host.begins(&yard, "child", &sent(TASK));
        let linked = link(&yard, host, "child");
        let other = Host::Claude.launches(&yard, "s9", "call-9", "Go on.");
        Host::Claude.hears(&yard, &other);
        for (turn, text) in [("t2", "Thanks."), ("t3", &sent("Go on."))] {
            host.hears(&yard, &host.prompts(&yard, "child", turn, text));
            assert_eq!(link(&yard, host, "child"), linked, "{host:?}");
        }
    }
}

#[test]
fn a_child_whose_launch_no_adapter_heard_has_a_launcher_that_is_not_known() {
    for host in HOSTS {
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
        stopped(&yard);
        host.begins(&yard, "child", &sent(TASK));
        let linked = link(&yard, host, "child");
        assert_eq!(linked["launcher"], "unknown", "{host:?}");
        assert_eq!(linked["role"], "review", "{host:?}");
        host.begins(&yard, "typed", TASK);
        assert_eq!(link(&yard, host, "typed"), json!(null), "{host:?}");
    }
}

#[test]
fn a_child_of_a_served_session_is_served_from_its_first_prompt_where_yard_client_waits() {
    for host in HOSTS {
        let yard = on_request(Yard::new());
        stopped(&yard);
        asks(&yard, "s1");
        Host::Claude.hears(&yard, &Host::Claude.launches(&yard, "s1", "call-1", TASK));
        host.begins(&yard, "child", &sent(TASK));
        assert_eq!(
            link(&yard, host, "child")["launcher"],
            Host::Claude.main("s1")
        );
        let args = ["protocol", "--host", host.name(), "--session", "child"];
        let told = document("protocol", &yard.run(&args));
        let working = &told["workingTree"];
        assert_eq!(working.get("onRequest"), None, "{host:?}: {working}");
        assert!(waits(&yard, "other"), "every other session waits on");
    }
}

#[test]
fn a_claude_child_that_waited_is_given_the_briefing_with_its_first_prompt() {
    let yard = on_request(Yard::new());
    stopped(&yard);
    asks(&yard, "s1");
    Host::Claude.hears(&yard, &Host::Claude.launches(&yard, "s1", "call-1", TASK));
    assert!(waits(&yard, "child"));
    let prompt = Host::Claude.prompts(&yard, "child", "t1", &sent(TASK));
    let told = json!({ "hookOutput": Host::Claude.hears(&yard, &prompt) });
    assert!(context(&told).is_some(), "{told}");
    let started = json!({ "hookOutput": Host::Claude.hears(&yard, &start(&yard, "child")) });
    assert_eq!(context(&told), context(&started));
}

#[test]
fn a_waiting_session_with_a_sender_line_and_no_launch_is_written_of_nowhere() {
    for host in HOSTS {
        let yard = on_request(Yard::new());
        stopped(&yard);
        host.begins(&yard, "child", &sent(TASK));
        assert_eq!(delegates(&yard), json!(null), "{host:?}");
    }
}

#[test]
fn a_session_resumed_under_its_own_id_is_not_heard_as_a_new_one() {
    let (yard, served) = open();
    let turn = |kind: &str, second: u32| {
        json!({"session": "old", "dir": dir(&yard), "host": "claude-code", "kind": kind,
            "at": format!("2026-01-01T10:00:{second:02}Z")})
    };
    post(&served, &[turn("turn.start", 1), turn("turn.end", 2)]);
    Host::Claude.begins(&yard, "old", &sent(TASK));
    assert_eq!(link(&yard, Host::Claude, "old"), json!(null));
}

#[test]
fn a_codex_child_that_waited_is_given_the_briefing_though_its_watch_hears_the_prompt_first() {
    let yard = on_request(Yard::new());
    stopped(&yard);
    asks(&yard, "s1");
    Host::Claude.hears(&yard, &Host::Claude.launches(&yard, "s1", "call-1", TASK));
    Host::Codex.hears(&yard, &Host::Codex.starts(&yard, "child"));
    // The watch links the session, and its worker goes on, before the hook is heard.
    let task = Host::Claude.main("s1");
    linked(&yard, (Host::Codex, "child"), &task, &dir(&yard));
    let prompt = Host::Codex.prompts(&yard, "child", "t1", &sent(TASK));
    let told = Host::Codex.hears(&yard, &prompt);
    let started = Host::Codex.hears(&yard, &Host::Codex.starts(&yard, "child"));
    assert!(context(&started).is_some(), "{started}");
    assert_eq!(context(&told), context(&started));
}

#[test]
fn a_prompt_in_a_tree_that_does_not_use_loft_is_written_of_nowhere() {
    let elsewhere = Scratch::empty();
    for host in [Host::Claude, Host::Codex] {
        let yard = launched(Host::Codex);
        let home = yard.scratch.home().join(".yard");
        let before = snapshot(&home);
        for mut hook in [
            host.starts(&yard, "child"),
            host.prompts(&yard, "child", "t1", &sent(TASK)),
        ] {
            hook["cwd"] = json!(elsewhere.0.canonicalize().unwrap());
            host.hears(&yard, &hook);
        }
        assert!(snapshot(&home) == before, "{host:?}: a file changed");
    }
}

#[test]
fn a_child_in_a_worktree_that_uses_no_loft_is_linked_wherever_in_it_its_launcher_was() {
    let mut yard = Yard::new();
    let there = Scratch::empty();
    let own = there.0.canonicalize().unwrap();
    for name in ["src", "docs"] {
        std::fs::create_dir(own.join(name)).unwrap();
    }
    yard.write("s1", ASK, &[]);
    stopped(&yard);
    let hears = |yard: &Yard, mut hook: Value, name: &str| {
        hook["cwd"] = json!(own.join(name));
        Host::Claude.hears(yard, &hook);
    };
    // Served there by its working stage, which lies in the tree that uses Loft.
    let launch = Host::Claude.launches(&yard, "s1", "call-1", TASK);
    hears(&yard, launch, "src");
    let prompt = Host::Claude.prompts(&yard, "child", "t1", &sent(TASK));
    // Each of the two directories is the top of a worktree of its own, then both lie in one.
    hears(&yard, prompt.clone(), "docs");
    assert_eq!(link(&yard, Host::Claude, "child"), json!(null));
    yard.git = yard.git.below("docs/");
    hears(&yard, prompt, "docs");
    let linked = link(&yard, Host::Claude, "child");
    assert_eq!(linked["launcher"], Host::Claude.main("s1"));
}

#[test]
fn a_child_in_no_git_worktree_is_linked_from_the_directory_its_launcher_was_in_alone() {
    let mut yard = Yard::new();
    let there = Scratch::empty();
    let own = there.0.canonicalize().unwrap();
    for name in ["scratch", "other"] {
        std::fs::create_dir(own.join(name)).unwrap();
    }
    yard.write("s1", ASK, &[]);
    stopped(&yard);
    let mut launch = Host::Claude.launches(&yard, "s1", "call-1", TASK);
    launch["cwd"] = json!(own.join("scratch"));
    Host::Claude.hears(&yard, &launch);
    assert_eq!(launches(&yard)[0]["dir"], json!(own.join("scratch")));
    // git now places neither the launch nor the child in a worktree.
    yard.git = GitScenario::outside_repository();
    let hears = |host: Host, name: &str| {
        let mut prompt = host.prompts(&yard, "child", "t1", &sent(TASK));
        prompt["cwd"] = json!(own.join(name));
        host.hears(&yard, &prompt);
        link(&yard, host, "child")
    };
    for host in [Host::Claude, Host::Codex] {
        assert_eq!(hears(host, "other"), json!(null), "{host:?}");
    }
    let linked = hears(Host::Codex, "scratch");
    assert_eq!(linked["launcher"], Host::Claude.main("s1"));
}

#[test]
fn a_grok_build_child_in_a_tree_that_uses_no_loft_is_linked_in_the_terminal_alone() {
    let yard = Yard::new();
    let there = Scratch::empty();
    let own = json!(there.0.canonicalize().unwrap());
    yard.write("s1", ASK, &[]);
    stopped(&yard);
    let mut launch = Host::Claude.launches(&yard, "s1", "call-1", TASK);
    launch["cwd"] = own.clone();
    Host::Claude.hears(&yard, &launch);
    for client in [Client::Window, Client::Terminal] {
        let host = Host::Grok(client);
        for mut hook in [
            host.starts(&yard, "child"),
            host.prompts(&yard, "child", "t1", &sent(TASK)),
        ] {
            match client {
                Client::Window => hook["workspace_roots"] = json!([own]),
                Client::Terminal => {
                    hook["cwd"] = own.clone();
                    hook["workspaceRoot"] = own.clone();
                }
            }
            host.hears(&yard, &hook);
        }
        let launcher = match client {
            Client::Window => json!(null),
            Client::Terminal => Host::Claude.main("s1"),
        };
        assert_eq!(
            link(&yard, host, "child")["launcher"],
            launcher,
            "{client:?}"
        );
    }
}
