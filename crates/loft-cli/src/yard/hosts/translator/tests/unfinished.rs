//! An edit of the specification that no id tells apart and whose end its host never tells, as where
//! the person rejects it: it is its agent's for as long as the turn it started in, and no longer.

use serde_json::Value;

use super::hosts::{At, HOSTS, Happens, Host};
use super::identities::{identified, next_stage};
use super::world::World;
use super::{BOTH, SESSION, SPEC, at, kinds};

/// Every host whose turns end in hooks of their own that name them.
const TURNING: [Host; 4] = [
    Host::Codex,
    Host::Parley,
    Host::GrokBuild,
    Host::GrokTerminal,
];

/// `host`'s hook for what `happens` at `at`, whose call no id tells apart.
fn unnamed(host: Host, at: At, happens: Happens) -> Value {
    identified(host, host.hook(at, happens), None)
}

/// `hooks` with no turn named in any of them.
fn turnless(mut hooks: Vec<Value>) -> Vec<Value> {
    for hook in &mut hooks {
        for field in ["turn_id", "round", "generation_id", "promptId", "timestamp"] {
            hook.as_object_mut().unwrap().remove(field);
        }
    }
    hooks
}

/// A session of `host` in the stage `build` of a repository that holds a specification.
fn world(host: Host) -> World {
    World::new().working(host, SESSION, "build").specified()
}

/// The agents `world` tells made an edit under `spec/`, `main` for the main agent.
fn editors(world: &World, host: Host) -> Vec<String> {
    let events = world.events(host, SESSION);
    let edits = events.iter().filter(|event| !event["edits"].is_null());
    let agent = |event: &Value| event["agent"]["id"].as_str().unwrap_or("main").to_owned();
    edits.map(agent).collect()
}

/// The turn the next prompt starts.
const NEXT: &str = "turn-two";

#[test]
fn an_edit_of_spec_left_unfinished_as_its_turn_ends_makes_no_later_call_an_edit() {
    let bounds: [(&str, &[Happens]); 3] = [
        ("its end", &[Happens::TurnEnds]),
        ("an interruption", &[Happens::Interrupted]),
        // A host may tell of an interrupted turn only by the prompt after it.
        ("the next prompt", &[]),
    ];
    for host in TURNING.into_iter().chain([Host::Copilot]) {
        for (bound, ends) in bounds {
            for named in [true, false] {
                let case = format!("{host:?}: {bound}, with turns named: {named}");
                assert_eq!(told_later(host, ends, named), [] as [&str; 0], "{case}");
            }
        }
    }
}

/// The agents told to have edited `spec/` once `host`'s main agent left an unnamed edit of it
/// unfinished, called another tool, met what `ends` its turn and ran a command in the next, where
/// `spec/` had changed meanwhile.
fn told_later(host: Host, ends: &[Happens], named: bool) -> Vec<String> {
    let words = |hooks: Vec<Value>| if named { hooks } else { turnless(hooks) };
    let mut world = world(host);
    let tree = world.tree();
    let first = at(&tree);
    let next = At {
        turn: NEXT,
        ..first
    };
    let mut hooks = vec![
        host.hook(first, Happens::SessionStarts),
        host.hook(first, Happens::Prompt("Go on")),
        unnamed(host, first, Happens::Edits("x", &BOTH[..1])),
        host.hook(first, Happens::Runs("one", "ls")),
        host.hook(first, Happens::Ends("one", Some(false), "")),
    ];
    hooks.extend(ends.iter().map(|end| host.hook(first, *end)));
    hooks.push(host.hook(next, Happens::Prompt("Go on")));
    world.hooks(host, &words(hooks));
    world.git = world.git.clone().with(" M", SPEC);
    let runs = vec![
        unnamed(host, next, Happens::Runs("y", "ls")),
        unnamed(host, next, Happens::Ends("y", Some(false), "")),
    ];
    world.hooks(host, &words(runs));
    let events = world.events(host, SESSION);
    assert!(
        kinds(&events).contains(&"spec.state"),
        "{host:?}: {events:?}"
    );
    let told = editors(&world, host);
    // The agent is in `spec`, and cannot leave its stage, only by an edit of its own.
    let held = world.write_stages(host, SESSION, &next_stage());
    assert_eq!(held, !told.is_empty(), "{host:?}");
    told
}

/// Whether `host` tells of an unnamed edit under `spec/` as it ends in the second turn, with what
/// `meanwhile` gives of the turn before and its own told of while it ran.
fn told_through(host: Host, meanwhile: impl Fn(At, At) -> Vec<Value>) -> bool {
    let mut world = world(host);
    let tree = world.tree();
    let before = at(&tree);
    let own = At {
        turn: NEXT,
        ..before
    };
    let mut hooks = vec![
        host.hook(before, Happens::SessionStarts),
        host.hook(before, Happens::Prompt("Go on")),
        host.hook(own, Happens::Prompt("Go on")),
        unnamed(host, own, Happens::Edits("x", &BOTH[..1])),
    ];
    hooks.extend(meanwhile(before, own));
    world.hooks(host, &hooks);
    assert_eq!(editors(&world, host), [] as [&str; 0], "{host:?}");
    world.git = world.git.clone().with(" M", SPEC);
    world.hooks(host, &[unnamed(host, own, Happens::Edited("x"))]);
    let told = editors(&world, host) == ["main"];
    // The edit moves the agent to `spec`, so that it cannot leave its stage.
    assert_eq!(world.write_stages(host, SESSION, &next_stage()), told);
    told
}

#[test]
fn an_unnamed_edit_of_spec_is_told_of_as_it_ends_whatever_its_own_turn_held_meanwhile() {
    for host in TURNING {
        let call = |_: At, own: At| {
            let runs = [
                Happens::Runs("one", "ls"),
                Happens::Ends("one", Some(false), ""),
            ];
            runs.map(|happens| host.hook(own, happens)).to_vec()
        };
        assert!(told_through(host, call), "{host:?}: another call");
        let steered = |_: At, own: At| vec![host.hook(own, Happens::Prompt("And so on"))];
        assert!(
            told_through(host, steered),
            "{host:?}: a prompt in the turn"
        );
        let late = |before: At, _: At| vec![host.hook(before, Happens::TurnEnds)];
        assert!(told_through(host, late), "{host:?}: a late end");
        // The Terminal UI names no turn as a call ends.
        if host != Host::GrokTerminal {
            let call = |before: At, _: At| {
                vec![unnamed(host, before, Happens::Ends("y", Some(false), ""))]
            };
            assert!(told_through(host, call), "{host:?}: a late end of a call");
        }
        let over = |_: At, own: At| vec![host.hook(own, Happens::TurnEnds)];
        assert!(!told_through(host, over), "{host:?}: its own end");
    }
}

#[test]
fn a_turn_the_guards_keep_going_keeps_its_unnamed_edit_and_the_one_let_go_does_not() {
    for host in HOSTS {
        for ends in [1, 2] {
            let mut world = world(host);
            let tree = world.tree();
            let main = at(&tree);
            // The agent is in `spec` by an edit its host names, with no approval of it sent.
            world.git = world.git.clone().with(" M", SPEC);
            let mut hooks = vec![
                host.hook(main, Happens::Prompt("Go on")),
                host.hook(main, Happens::Edits("one", &BOTH[..1])),
                host.hook(main, Happens::Edited("one")),
                unnamed(host, main, Happens::Edits("x", &BOTH[..1])),
            ];
            hooks.extend(vec![host.hook(main, Happens::TurnEnds); ends]);
            hooks.push(unnamed(host, main, Happens::Edited("x")));
            let answers = world.hooks(host, &hooks);
            let stopped = answers[4..4 + ends].iter().map(|a| host.stops(&a["reply"]));
            assert!(
                stopped.eq([true, false][..ends].iter().copied()),
                "{host:?}"
            );
            // The first is the named edit's own.
            let told = editors(&world, host).len() - 1;
            assert_eq!(told, usize::from(ends == 1), "{host:?}: {ends}");
        }
    }
}

#[test]
fn the_end_of_one_agent_s_turn_leaves_the_unnamed_edits_of_the_others_to_their_own_ends() {
    for host in HOSTS {
        let mut world = world(host);
        let tree = world.tree();
        let main = at(&tree);
        let child = |id| At {
            subagent: Some((id, Some("reviewer"))),
            ..main
        };
        let [one, other] = ["one", "other"].map(child);
        world.hooks(
            host,
            &[
                host.hook(main, Happens::Prompt("Go on")),
                host.hook(one, Happens::SubagentStarts),
                host.hook(other, Happens::SubagentStarts),
                unnamed(host, one, Happens::Edits("x", &BOTH[..1])),
                unnamed(host, other, Happens::Edits("y", &BOTH[..1])),
                // The one is over, and the person's next prompt begins the main agent's next turn.
                host.hook(one, Happens::Interrupted),
                host.hook(At { turn: NEXT, ..main }, Happens::Prompt("Go on")),
            ],
        );
        world.git = world.git.clone().with(" M", SPEC);
        let ends = [
            unnamed(host, one, Happens::Ends("z", Some(false), "")),
            unnamed(host, other, Happens::Edited("y")),
        ];
        world.hooks(host, &ends);
        assert_eq!(editors(&world, host), ["other"], "{host:?}");
    }
}
