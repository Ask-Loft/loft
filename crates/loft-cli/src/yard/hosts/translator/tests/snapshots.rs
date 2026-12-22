//! What a hook may make of what the session kept before it: the commit a shell call started from,
//! and the agents that ran as its facts were read, which may be others once it is translated.

use serde_json::{Value, json};

use super::hosts::{At, HOSTS, Happens, Host, raced};
use super::world::World;
use super::{BOTH, SESSION, at, judgments, kinds, replies};

/// A call that is watched, since the guard cannot read what its script commits.
const SCRIPT: Happens = Happens::Runs("call-one", "./script.sh");

#[test]
fn an_allowed_spec_edit_with_a_blank_id_still_reports_the_change() {
    let activated = HOSTS.map(|host| {
        let mut world = World::new().working(host, SESSION, "build").specified();
        let answers = replies(&world, host, &[Happens::Edits("", &BOTH[..1])]);
        assert!(!host.stops(&answers[0]));
        world.git = world.git.clone().with(" M", BOTH[0]);
        replies(&world, host, &[Happens::Edited("")]);
        let next = json!([
            {"id":"build","kind":"stage","title":"build","goal":"build","status":"done"},
            {"id":"next","kind":"stage","title":"next","goal":"next","status":"active"}
        ]);
        !world.write_stages(host, SESSION, &next)
    });
    assert_eq!(activated, [false, false]);
}

#[test]
fn a_child_identified_during_translation_never_inherits_a_different_tree_s_answer() {
    let host = Host::Parley;
    let world = World::new().working(host, SESSION, "build");
    let dir = world.tree().with_file_name("other");
    std::fs::create_dir_all(dir.join("spec")).unwrap();
    std::fs::write(dir.join("spec/loftspec.yaml"), "").unwrap();
    let (main, child) = agents(&dir);
    let untyped = At {
        subagent: Some(("child", None)),
        ..main
    };
    let first = host.hook(main, Happens::SessionStarts);
    let end = host.hook(untyped, Happens::Edited("one"));
    let start = host.hook(child, Happens::SubagentStarts);
    let (_, events) = race(&world, &[first], (end, start));
    assert!(!kinds(&events).contains(&"spec.state"), "{events:?}");
}

#[test]
fn a_main_turn_interruption_also_disarms_a_session_after_its_tree_leaves_loft() {
    let host = Host::Codex;
    let mut world = World::new();
    let tree = world.tree();
    let (main, child) = agents(&tree);
    world.hooks(
        host,
        &[
            host.hook(main, Happens::Prompt("Go")),
            host.hook(
                At {
                    turn: "child-turn",
                    ..child
                },
                Happens::SubagentStarts,
            ),
        ],
    );
    let state = world.kept(host, SESSION);
    assert_eq!(state["notifications"]["callers"][SESSION]["armed"], true);
    assert_eq!(state["subagents"]["child"], "reviewer");
    world.git = software_plant::GitScenario::clean_on("feat/shelf");
    let answers = world.hooks(host, &[host.hook(main, Happens::Interrupted)]);
    assert!(answers[0]["error"].is_null(), "{answers:?}");
    let state = world.kept(host, SESSION);
    assert_eq!(state["usage"]["active"][SESSION]["ended"], true);
    assert_eq!(state["notifications"]["callers"][SESSION]["armed"], false);
}

#[test]
fn an_ambiguous_interruption_without_a_turn_keeps_accounting_for_the_parent() {
    let host = Host::Codex;
    let world = World::new().working(host, SESSION, "build");
    let tree = world.tree();
    let (main, child) = agents(&tree);
    let mut interrupt = host.hook(main, Happens::Interrupted);
    interrupt.as_object_mut().unwrap().remove("turn_id");
    let hooks = [
        host.hook(main, Happens::Prompt("Go")),
        host.hook(main, Happens::Requested("one", 4, 2)),
        host.hook(child, Happens::SubagentStarts),
        interrupt,
        host.hook(child, Happens::SubagentEnds),
        host.hook(main, Happens::Requested("two", 4, 2)),
    ];
    let answers = world.hooks(host, &hooks);
    assert!(answers.iter().all(|a| a["error"].is_null()), "{answers:?}");
    let events = world.events(host, SESSION);
    assert_eq!(
        kinds(&events)
            .iter()
            .filter(|kind| **kind == "request")
            .count(),
        2,
        "{:?}",
        kinds(&events)
    );
}

#[test]
fn a_child_start_without_a_type_keeps_unnamed_calls_ambiguous() {
    let stopped = HOSTS.map(|host| {
        let world = World::new().working(host, SESSION, "build");
        let tree = world.tree();
        let main = at(&tree);
        let child = At {
            subagent: Some(("child", None)),
            ..main
        };
        let hooks = [
            host.hook(child, Happens::SubagentStarts),
            host.hook(main, Happens::Edits("mixed", &BOTH)),
        ];
        let answers = world.hooks(host, &hooks);
        assert!(answers.iter().all(|a| a["error"].is_null()), "{answers:?}");
        host.stops(&answers[1]["reply"])
    });
    assert_eq!(stopped, [false, false]);
}

#[test]
fn a_refused_edit_with_an_empty_call_id_leaves_the_agent_out_of_spec() {
    let stopped = HOSTS.map(|host| {
        let world = World::new().working(host, SESSION, "build");
        let answers = replies(
            &world,
            host,
            &[Happens::Edits("", &BOTH), Happens::TurnEnds],
        );
        assert!(host.stops(&answers[0]));
        host.stops(&answers[1])
    });
    assert_eq!(stopped, [false, false]);
}

#[test]
fn a_stage_activation_sees_the_same_queued_spec_edit_as_the_hook() {
    let activated = HOSTS.map(|host| {
        let world = World::new().working(host, SESSION, "build");
        let answers = replies(
            &world,
            host,
            &[Happens::Edits("one", &BOTH[..1]), Happens::TurnEnds],
        );
        assert!(host.stops(&answers[1]));
        world.write_stages(
            host,
            SESSION,
            &json!([
                {"id":"build","kind":"stage","title":"build","goal":"build","status":"done"},
                {"id":"next","kind":"stage","title":"next","goal":"next","status":"active"}
            ]),
        );
        let log =
            std::fs::read_to_string(world.tree().join(".yard/feat/shelf/yardlog.yaml")).unwrap();
        log.contains("id: next")
    });
    assert_eq!(activated, [false, false]);
}

#[test]
fn a_known_child_uses_the_same_stage_tree_with_and_without_its_type() {
    let answer = |host: Host, typed: bool| {
        let world = World::new().working(host, SESSION, "build");
        let dir = world.tree().with_file_name("other");
        std::fs::create_dir_all(dir.join("spec")).unwrap();
        std::fs::write(dir.join("spec/loftspec.yaml"), "").unwrap();
        let (main, child) = agents(&dir);
        let actor = At {
            subagent: Some(("child", typed.then_some("reviewer"))),
            ..main
        };
        let hooks = [
            host.hook(main, Happens::SessionStarts),
            host.hook(child, Happens::SubagentStarts),
            host.hook(actor, Happens::Edited("one")),
        ];
        let answers = world.hooks(host, &hooks);
        assert!(answers.iter().all(|a| a["error"].is_null()), "{answers:?}");
        let events = world.events(host, SESSION);
        assert!(kinds(&events).contains(&"tool.end"));
        kinds(&events).contains(&"spec.state")
    };
    assert_eq!(
        HOSTS.map(|host| answer(host, false)),
        HOSTS.map(|host| answer(host, true))
    );
}

/// The same repository once a commit of `spec/` and other files was made in it.
fn committed(mut world: World) -> World {
    world.git = world.git.clone().committed("c0ffee", &BOTH);
    world
}

/// A repository with a specification and Yard Log open by `host`'s session.
fn working(host: Host) -> World {
    let mut world = World::new().working(host, SESSION, "build").specified();
    world.git = world.git.clone().committed("feed00", &["README.md"]);
    world
}

#[test]
fn only_a_shell_call_s_end_reports_the_commit_made_since_its_start() {
    for host in HOSTS {
        for (ends, expected) in [
            (
                Happens::Ends("call-one", Some(false), ""),
                vec![("spec-and-code-in-one-commit", "recorded")],
            ),
            // An earlier adapter kept a commit before an edit that named no file, too.
            (Happens::Edited("call-one"), vec![]),
        ] {
            let world = working(host);
            replies(&world, host, &[SCRIPT]);
            assert_eq!(heads(&world, host), 1, "{host:?}");
            let world = committed(world);
            replies(&world, host, &[ends]);
            let events = world.events(host, SESSION);
            assert_eq!(judgments(&events), expected, "{host:?}");
            assert_eq!(heads(&world, host), 0, "{host:?}: the call has ended");
        }
    }
}

/// How many calls `host` still keeps a commit for.
fn heads(world: &World, host: Host) -> usize {
    let kept = world.kept(host, SESSION);
    let kept = kept.pointer("/rules/heads").unwrap_or(&kept["heads"]);
    kept.as_array().unwrap().len()
}

/// Runs `first`, then `hook` with `other` answered between its two steps, each an actor's and
/// what happens, and gives the reply to `hook` and the events it and `other` made.
fn race(world: &World, first: &[Value], (hook, other): (Value, Value)) -> (Value, Vec<Value>) {
    let parley = Host::Parley;
    world.hooks(parley, first);
    let before = world.events(parley, SESSION).len();
    let answers = world.hooks(parley, &[raced(hook, other)]);
    assert!(answers[0]["error"].is_null(), "{answers:?}");
    let events = world.events(parley, SESSION).split_off(before);
    (answers[0]["reply"].clone(), events)
}

#[test]
fn a_call_that_names_no_agent_is_nobody_s_once_a_subagent_starts_before_it_is_kept() {
    let parley = Host::Parley;
    let ends = Happens::Ends("call-one", Some(false), "");
    for (first, happens) in [
        (None, Happens::Edits("call-two", &BOTH)),
        (None, SCRIPT),
        (Some(SCRIPT), ends),
    ] {
        let mut world = working(parley);
        let tree = world.tree();
        let (main, child) = agents(&tree);
        let first: Vec<Value> = first.iter().map(|what| parley.hook(main, *what)).collect();
        world.hooks(parley, &first);
        if !first.is_empty() {
            world = committed(world);
        }
        let hooks = (
            parley.hook(main, happens),
            parley.hook(child, Happens::SubagentStarts),
        );
        let (reply, events) = race(&world, &[], hooks);
        assert_eq!(reply, json!({"go": true}));
        assert_eq!(kinds(&events), ["subagent.start"], "{events:?}");
        assert_eq!(heads(&world, parley), 0);
    }
}

#[test]
fn a_hook_that_names_no_agent_stays_nobody_s_once_the_subagent_that_ran_ends() {
    let parley = Host::Parley;
    for happens in [
        Happens::Edits("call-two", &["src/lib.rs"]),
        SCRIPT,
        Happens::Ends("call-two", Some(true), ""),
        Happens::TurnEnds,
        Happens::Interrupted,
    ] {
        let world = working(parley);
        let tree = world.tree();
        let (main, child) = agents(&tree);
        let planning = At {
            planning: true,
            ..main
        };
        let hooks = (
            parley.hook(planning, happens),
            parley.hook(child, Happens::SubagentEnds),
        );
        let starts = parley.hook(child, Happens::SubagentStarts);
        let (reply, events) = race(&world, &[starts], hooks);
        assert_eq!(reply, json!({"go": true}));
        assert_eq!(kinds(&events), ["subagent.end"], "{events:?}");
        assert_eq!(heads(&world, parley), 0);
    }
}

#[test]
fn a_call_whose_agent_is_certain_is_judged_whatever_starts_or_ends_meanwhile() {
    let parley = Host::Parley;
    let edit = Happens::Edits("call-two", &BOTH);
    let world = working(parley);
    let tree = world.tree();
    let (main, child) = agents(&tree);
    let sibling = At {
        subagent: Some(("sibling", Some("reviewer"))),
        ..main
    };
    let untyped = At {
        subagent: Some(("child", None)),
        ..main
    };
    let starts = |who| parley.hook(who, Happens::SubagentStarts);
    let refused = [("spec-and-code-in-one-edit", "refused")];
    let (reply, events) = race(&world, &[], (parley.hook(child, edit), starts(sibling)));
    assert!(parley.stops(&reply), "{events:?}");
    assert_eq!(judgments(&events), refused);
    // The hook leaves out a type only the session knew, until the subagent ended.
    let ends = parley.hook(untyped, Happens::SubagentEnds);
    let (reply, events) = race(&world, &[starts(child)], (parley.hook(untyped, edit), ends));
    assert!(parley.stops(&reply), "{events:?}");
    assert_eq!(judgments(&events), refused);
    for event in events {
        assert_eq!(event["agent"]["id"], "child", "{event}");
    }
}

/// The session's main agent, and its subagent `child`.
fn agents(tree: &std::path::Path) -> (At<'_>, At<'_>) {
    let main = at(tree);
    let child = At {
        subagent: Some(("child", Some("reviewer"))),
        ..main
    };
    (main, child)
}
