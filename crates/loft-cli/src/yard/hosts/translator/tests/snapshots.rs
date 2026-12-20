//! What a hook may make of what the session kept before it: the commit a shell call started from,
//! and the agents that ran as its facts were read, which may be others once it is translated.

use serde_json::{Value, json};

use super::hosts::{At, HOSTS, Happens, Host, raced};
use super::world::World;
use super::{BOTH, SESSION, at, judgments, kinds, replies};

/// A call that is watched, since the guard cannot read what its script commits.
const SCRIPT: Happens = Happens::Runs("call-one", "./script.sh");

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
