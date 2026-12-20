//! Who a hook belongs to where its host's identities fall short: a subagent named without its type,
//! a call with no id it can be told by, and the events a command's guards must hear of an agent
//! that its adapter has yet to post.

use serde_json::{Value, json};

use super::hosts::{At, HOSTS, Happens, Host};
use super::world::World;
use super::{BOTH, SESSION, at, judgments, kinds, replies};

#[test]
fn a_subagent_named_without_its_type_runs_until_it_ends_and_then_unnamed_calls_are_the_main_agent_s()
 {
    for host in HOSTS {
        let world = World::new().working(host, SESSION, "build");
        let tree = world.tree();
        let main = at(&tree);
        let untyped = At {
            subagent: Some(("child", None)),
            ..main
        };
        let typed = At {
            subagent: Some(("child", Some("reviewer"))),
            ..main
        };
        let edit = |call| host.hook(main, Happens::Edits(call, &BOTH));
        let hooks = [
            host.hook(untyped, Happens::SubagentStarts),
            edit("one"),
            host.hook(typed, Happens::SubagentStarts),
            edit("two"),
            host.hook(untyped, Happens::SubagentEnds),
            edit("three"),
        ];
        let answers = world.hooks(host, &hooks);
        let stopped: Vec<bool> = answers.iter().map(|a| host.stops(&a["reply"])).collect();
        assert_eq!(
            stopped,
            [false, false, false, false, false, true],
            "{host:?}"
        );
        let events = world.events(host, SESSION);
        assert_eq!(
            judgments(&events),
            [("spec-and-code-in-one-edit", "refused")],
            "{host:?}"
        );
    }
}

/// `hook` with its call's id, in its host's words, `id` or none at all.
fn identified(host: Host, mut hook: Value, id: Option<&str>) -> Value {
    let field = match host {
        Host::Codex => "tool_use_id",
        Host::Parley => "ref",
    };
    match id {
        Some(id) => hook[field] = json!(id),
        None => drop(hook.as_object_mut().unwrap().remove(field)),
    }
    hook
}

#[test]
fn a_call_that_no_id_tells_apart_is_still_refused_but_makes_no_activity_of_its_own() {
    for host in HOSTS {
        for id in [None, Some(""), Some("  ")] {
            let world = World::new().working(host, SESSION, "build");
            let tree = world.tree();
            let edit =
                |paths| identified(host, host.hook(at(&tree), Happens::Edits("x", paths)), id);
            let hooks = [
                edit(&BOTH),
                edit(&BOTH[1..]),
                host.hook(at(&tree), Happens::TurnEnds),
            ];
            let answers = world.hooks(host, &hooks);
            let stopped: Vec<bool> = answers.iter().map(|a| host.stops(&a["reply"])).collect();
            assert_eq!(stopped, [true, false, false], "{host:?} {id:?}");
            let events = world.events(host, SESSION);
            assert_eq!(
                kinds(&events),
                ["guard", "guard", "turn.end"],
                "{host:?} {id:?}"
            );
            // The edit refused stays refused, and the first edit of code in the stage is told of.
            assert_eq!(
                judgments(&events),
                [
                    ("spec-and-code-in-one-edit", "refused"),
                    ("build-without-approved-plan", "told")
                ],
                "{host:?} {id:?}"
            );
        }
    }
}

#[test]
fn a_command_s_guards_hear_only_the_events_its_own_host_s_adapter_holds() {
    let next = json!([
        {"id": "build", "kind": "stage", "title": "build", "goal": "build", "status": "done"},
        {"id": "next", "kind": "stage", "title": "next", "goal": "next", "status": "active"}
    ]);
    for host in HOSTS {
        let world = World::new().working(host, SESSION, "build");
        replies(&world, host, &[Happens::Edits("one", &BOTH[..1])]);
        // The other host's session of the same id is in `build`, whatever this one's adapter holds.
        let elsewhere = json!([{"id": "elsewhere", "kind": "stage", "title": "elsewhere",
            "goal": "elsewhere", "status": "active"}]);
        assert!(
            !world.write_as_shipped(host.other(), SESSION, &elsewhere),
            "{host:?}"
        );
        assert!(world.write_stages(host, SESSION, &next), "{host:?}");
    }
    // Only the shipped adapters' queues are known to the shipped `loft`.
    let world = World::new().working(Host::Parley, SESSION, "build");
    replies(&world, Host::Parley, &[Happens::Edits("one", &BOTH[..1])]);
    assert!(!world.write_as_shipped(Host::Parley, SESSION, &next));
    let world = World::new().working(Host::Codex, SESSION, "build");
    replies(&world, Host::Codex, &[Happens::Edits("one", &BOTH[..1])]);
    assert!(world.write_as_shipped(Host::Codex, SESSION, &next));
}
