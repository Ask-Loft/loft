//! The conformance every provider is held to (the Feature "Translate host observations"): the
//! same things happen to a session of each host, told in that host's own words, and come to the
//! same activity and the same judgments. A provider joins by being one of `HOSTS`.

mod claude;
mod hosts;
mod identities;
mod parity;
mod snapshots;
mod startup;
mod world;

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::actor::identity::session_key;

use hosts::{At, HOSTS, Happens, Host};
use world::World;

/// A file under the specification, and one elsewhere in the tree.
const BOTH: [&str; 2] = ["spec/shelf.yaml", "src/lib.rs"];

const SESSION: &str = "a-session";

/// The main agent of [`SESSION`] in its first turn, in `dir`.
fn at(dir: &Path) -> At<'_> {
    At {
        session: SESSION,
        dir,
        turn: "turn-one",
        planning: false,
        subagent: None,
    }
}

/// `host`'s words for each thing that `happens` to the main agent in the world's tree.
fn told(world: &World, host: Host, happens: &[Happens]) -> Vec<Value> {
    let tree = world.tree();
    let hooks = happens.iter().map(|happens| host.hook(at(&tree), *happens));
    hooks.collect()
}

/// Runs each thing that `happens` through `host`, which answers each, and gives its replies.
fn replies(world: &World, host: Host, happens: &[Happens]) -> Vec<Value> {
    let answers = world.hooks(host, &told(world, host, happens));
    let reply = |answer: &Value| {
        assert!(answer["error"].is_null(), "{host:?}: {answer}");
        answer["reply"].clone()
    };
    answers.iter().map(reply).collect()
}

fn kinds(events: &[Value]) -> Vec<&str> {
    let kinds = events.iter().map(|event| event["kind"].as_str().unwrap());
    kinds.collect()
}

/// `events` with what is each host's own left out: its name, its descriptor, its tools' names, the
/// scratch directory it ran in and the time, which a host's waits move on.
fn shared(events: &[Value]) -> Vec<Value> {
    let mut events = events.to_vec();
    for event in &mut events {
        for own in ["host", "adapter", "tool", "dir", "at"] {
            event.as_object_mut().unwrap().remove(own);
        }
    }
    events
}

/// The rule and the response of each `guard` event of `events`.
fn judgments(events: &[Value]) -> Vec<(&str, &str)> {
    let guards = events.iter().filter(|event| event["kind"] == "guard");
    let judged = guards.map(|event| {
        (
            event["rule"].as_str().unwrap(),
            event["response"].as_str().unwrap(),
        )
    });
    judged.collect()
}

#[test]
fn each_provider_names_its_own_host_whatever_host_its_hook_names() {
    for host in HOSTS {
        let world = World::new();
        let mut hooks = told(&world, host, &[Happens::Prompt("Go on"), Happens::TurnEnds]);
        for hook in &mut hooks {
            for field in ["host", "adapter", "provider"] {
                hook[field] = json!(host.other().name());
            }
        }
        world.hooks(host, &hooks);
        let events = world.events(host, SESSION);
        assert!(kinds(&events).contains(&"turn.end"), "{host:?}: {events:?}");
        for event in events {
            assert_eq!(event["host"], host.name(), "{event}");
        }
        assert!(world.kept(host.other(), SESSION).is_null());
    }
}

#[test]
fn an_invalid_caller_or_a_relative_directory_writes_nothing_of_a_session() {
    for host in HOSTS {
        let world = World::new();
        let tree = world.tree();
        let valid = at(&tree);
        let invalid = [
            At {
                session: "../outside",
                ..valid
            },
            At {
                session: "",
                ..valid
            },
            At {
                dir: Path::new("src"),
                ..valid
            },
            At {
                subagent: Some(("../outside", Some("reviewer"))),
                ..valid
            },
        ];
        let hooks = invalid.map(|at| host.hook(at, Happens::Prompt("Go on")));
        for answer in world.hooks(host, &hooks) {
            assert!(answer["error"].is_string(), "{host:?}: {answer}");
        }
        assert!(!world.machine().exists(), "{host:?}");
        world.hooks(host, &[host.hook(valid, Happens::Prompt("Go on"))]);
        assert_eq!(kinds(&world.events(host, SESSION))[0], "turn.start");
    }
}

#[test]
fn an_ambiguous_tool_call_is_neither_activity_nor_a_breach_of_any_agent() {
    for host in HOSTS {
        let world = World::new().working(host, SESSION, "build");
        let tree = world.tree();
        let main = at(&tree);
        let named = |kind| At {
            subagent: Some(("child", kind)),
            ..main
        };
        let edit = Happens::Edits("call-one", &BOTH);
        let untyped = host.hook(named(None), edit);
        let starts = host.hook(named(Some("reviewer")), Happens::SubagentStarts);
        let unnamed = host.hook(main, edit);
        let answers = world.hooks(host, &[untyped.clone(), starts, unnamed.clone()]);
        assert!(!host.stops(&answers[0]["reply"]), "{host:?}: {answers:?}");
        assert!(!host.stops(&answers[2]["reply"]), "{host:?}: {answers:?}");
        assert_eq!(kinds(&world.events(host, SESSION)), ["subagent.start"]);
        // The same calls are judged once the session knows whose they are.
        let ends = host.hook(named(None), Happens::SubagentEnds);
        let answers = world.hooks(host, &[untyped, ends, unnamed]);
        assert!(host.stops(&answers[0]["reply"]), "{host:?}: {answers:?}");
        assert!(host.stops(&answers[2]["reply"]), "{host:?}: {answers:?}");
        let events = world.events(host, SESSION);
        let guards = events.iter().filter(|event| event["kind"] == "guard");
        let agents: Vec<&Value> = guards.map(|event| &event["agent"]["id"]).collect();
        assert_eq!(agents, [&json!("child"), &Value::Null], "{host:?}");
    }
}

#[test]
fn no_event_keeps_the_hook_its_prompt_or_a_tool_s_arguments_or_result() {
    for host in HOSTS {
        let world = World::new().working(host, SESSION, "build");
        let path = ["spec/SECRET-PATH.yaml", "src/SECRET-PATH.rs"];
        let mut hooks = told(
            &world,
            host,
            &[
                Happens::Prompt("SECRET-PROMPT"),
                Happens::Runs("call-one", "echo SECRET-ARGUMENT > SECRET-FILE"),
                Happens::Ends("call-one", Some(true), "SECRET-RESULT"),
                Happens::Edits("call-two", &path),
                Happens::Runs("call-three", "cat spec/SECRET-READ.yaml"),
                Happens::TurnEnds,
            ],
        );
        for hook in &mut hooks {
            hook["transcript"] = json!({"nested": ["SECRET-NATIVE"]});
        }
        world.hooks(host, &hooks);
        let events = world.events(host, SESSION);
        assert!(events.len() >= 6, "{host:?}: {events:?}");
        let kept = world.kept(host, SESSION).to_string();
        assert!(!kept.contains("SECRET"), "{host:?}: {kept}");
    }
}

#[test]
fn a_new_session_outside_a_tree_that_uses_loft_gets_no_context_and_no_activity() {
    let happens = [
        Happens::SessionStarts,
        Happens::Prompt("Go on"),
        Happens::Edits("call-one", &BOTH),
        Happens::TurnEnds,
    ];
    for host in HOSTS {
        let outside = World::outside_loft();
        for reply in replies(&outside, host, &happens) {
            assert_eq!(host.context(&reply), None, "{host:?}: {reply}");
        }
        assert!(!outside.machine().exists(), "{host:?}");
        let inside = World::new();
        let started = &replies(&inside, host, &happens)[0];
        assert!(host.context(started).is_some(), "{host:?}: {started}");
        assert!(!inside.events(host, SESSION).is_empty(), "{host:?}");
    }
}

#[test]
fn hosts_that_share_a_session_id_are_each_briefed_as_their_own_caller() {
    let stage = |host: Host| format!("work-in-{}", host.name());
    let world = HOSTS.into_iter().fold(World::new(), |world, host| {
        world.working(host, SESSION, &stage(host))
    });
    for host in HOSTS {
        let reply = &replies(&world, host, &[Happens::SessionStarts])[0];
        let context = host.context(reply).unwrap();
        let own = format!("Your working stage: `{}`", stage(host));
        let other = format!("Your working stage: `{}`", stage(host.other()));
        assert!(context.contains(&own), "{host:?}: {context}");
        assert!(!context.contains(&other), "{host:?}: {context}");
    }
    // Each briefing is recorded as its own caller's last read.
    let read: Value =
        serde_json::from_slice(&fs::read(world.machine().join("last-read.json")).unwrap()).unwrap();
    let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
    assert_eq!(logs.len(), 1, "{read}");
    let readers = HOSTS.map(|host| session_key(host.name(), SESSION));
    for reader in readers {
        assert_eq!(logs[0][&reader], 2, "{read}");
    }
}

#[test]
fn equivalent_hooks_make_one_sequence_of_events_under_each_host_s_own_name() {
    let sequences = HOSTS.map(|host| {
        let world = World::new();
        let tree = world.tree();
        let main = at(&tree);
        let planning = At {
            planning: true,
            ..main
        };
        let child = At {
            subagent: Some(("child", Some("reviewer"))),
            ..main
        };
        let next = At {
            turn: "turn-two",
            ..main
        };
        let hooks = [
            (main, Happens::SessionStarts),
            (planning, Happens::Prompt("Plan it")),
            (
                planning,
                Happens::Runs("call-one", "loft check && cat spec/a.yaml"),
            ),
            (planning, Happens::Ends("call-one", Some(false), "fine")),
            (main, Happens::TurnEnds),
            (next, Happens::Prompt("Build it")),
            (child, Happens::SubagentStarts),
            (child, Happens::Edits("call-two", &["src/lib.rs"])),
            (child, Happens::Ends("call-two", Some(true), "no")),
            (child, Happens::SubagentEnds),
            (next, Happens::Ends("call-three", None, "?")),
            (next, Happens::Interrupted),
            (next, Happens::SessionEnds),
        ];
        let hooks = hooks.map(|(at, happens)| host.hook(at, happens));
        for answer in world.hooks(host, &hooks) {
            assert!(answer["error"].is_null(), "{host:?}: {answer}");
        }
        let mut events = world.events(host, SESSION);
        // Codex accounts for a turn whose usage it never saw; that is its adapter's, not shared.
        events.retain(|event| event["kind"] != "request");
        for event in &events {
            assert_eq!(event["host"], host.name());
            assert_eq!(event["session"], SESSION);
            assert_eq!(event["dir"], json!(tree));
        }
        let described: Vec<bool> = events.iter().map(|e| e["adapter"].is_object()).collect();
        let first_and_turns: Vec<bool> = events
            .iter()
            .enumerate()
            .map(|(place, event)| place == 0 || event["kind"] == "turn.start")
            .collect();
        assert_eq!(described, first_and_turns, "{host:?}");
        shared(&events)
    });
    assert_eq!(
        kinds(&sequences[0]),
        [
            "plan.start",
            "turn.start",
            "tool.start",
            "tool.end",
            "plan.end",
            "turn.end",
            "turn.start",
            "subagent.start",
            "tool.start",
            "tool.end",
            "subagent.end",
            "tool.end",
            "turn.end",
        ]
    );
    assert_eq!(sequences[0][2]["loft"], json!(["check"]));
    assert_eq!(sequences[0][2]["reads"], json!(["spec"]));
    assert_eq!(sequences[0][8]["edits"], json!(["code"]));
    assert_eq!(sequences[0][9]["failed"], true);
    assert_eq!(sequences[0], sequences[1]);
}

/// What a session that breaks each rule in turn comes to: the rules broken with the responses,
/// whether each call was stopped, and how many times the turn ended.
struct Verdicts {
    rules: Vec<(String, String)>,
    stopped: Vec<bool>,
    ended: usize,
}

/// The verdicts at `level`, for which the hosts must agree on every event.
fn judged_at(level: &str) -> Verdicts {
    let [first, second] = HOSTS.map(|host| {
        let mut world = World::new().working(host, SESSION, "build");
        world.git = BOTH.iter().fold(
            world.git.clone().with_config("loft.guards", level),
            |git, path| git.with("M ", path),
        );
        let replies = replies(
            &world,
            host,
            &[
                Happens::Prompt("Go on"),
                Happens::Edits("call-one", &BOTH),
                Happens::Runs("call-two", "git commit -m both"),
                // This edit moves the agent to `spec`, which only the events its adapter has yet
                // to post tell.
                Happens::Edits("call-three", &BOTH[..1]),
                Happens::Edits("call-four", &BOTH[1..]),
                Happens::TurnEnds,
                Happens::TurnEnds,
            ],
        );
        let events = world.events(host, SESSION);
        let happened: Vec<Value> = shared(&events)
            .into_iter()
            .filter(|event| event["kind"] != "request")
            .collect();
        let stopped: Vec<bool> = replies.iter().map(|reply| host.stops(reply)).collect();
        (happened, stopped)
    });
    assert_eq!(first, second, "at {level}");
    let rules = judgments(&first.0)
        .into_iter()
        .map(|(rule, response)| (rule.to_owned(), response.to_owned()))
        .collect();
    let ended = kinds(&first.0)
        .into_iter()
        .filter(|kind| *kind == "turn.end");
    Verdicts {
        rules,
        ended: ended.count(),
        stopped: first.1,
    }
}

#[test]
fn the_same_edit_commit_and_turn_s_end_are_judged_alike_at_each_level() {
    let each = |response: &str, rules: &[&str]| -> Vec<(String, String)> {
        let judged = rules.iter().map(|rule| (*rule, response));
        judged.map(|(a, b)| (a.to_owned(), b.to_owned())).collect()
    };
    let judged = judged_at("enforce");
    let mut expected = each(
        "refused",
        &[
            "spec-and-code-in-one-edit",
            "spec-and-code-in-one-commit",
            "code-in-spec",
            "turn-end-in-spec",
        ],
    );
    assert_eq!(judged.rules, expected);
    assert_eq!(
        judged.stopped,
        [false, true, true, false, true, true, false]
    );
    assert_eq!(judged.ended, 1, "a turn held open has not ended");
    for (level, response) in [("warn", "told"), ("record", "recorded")] {
        let judged = judged_at(level);
        for rule in &mut expected {
            response.clone_into(&mut rule.1);
        }
        let mut twice = expected.clone();
        twice.push(expected[3].clone());
        assert_eq!(
            judged.rules, twice,
            "a turn no guard holds open ends each time"
        );
        assert_eq!(judged.stopped, [false; 7], "at {level}");
        assert_eq!(judged.ended, 2, "at {level}");
    }
}

#[test]
fn a_counter_a_provider_lacks_is_left_out_of_its_requests_and_never_zero() {
    let happens = [
        Happens::Prompt("Go on"),
        Happens::Requested("request-one", 20, 3),
    ];
    for host in HOSTS {
        let world = World::new();
        let mut hooks = told(&world, host, &happens);
        if host == Host::Parley {
            // A count its adapter declares no counter for is not passed off as one.
            hooks[1]["stored"] = json!(9);
        }
        world.hooks(host, &hooks);
        let events = world.events(host, SESSION);
        assert_eq!(kinds(&events), ["turn.start", "request"], "{host:?}");
        assert_eq!(
            events[1]["tokens"],
            json!({"input": 20, "cacheRead": 0, "output": 3}),
            "{host:?}"
        );
        // Codex sets a zero it cannot vouch for aside, which would hide one made up here.
        assert!(events[1]["usageSource"]["reported"].is_null(), "{host:?}");
        let usage = events[0]["adapter"]["capabilities"]["usage"].to_string();
        assert_eq!(usage.contains("cacheWrite"), host == Host::Codex, "{usage}");
    }
    // One its adapter declares is left out too, where the host says nothing of it.
    let world = World::new();
    let mut hooks = told(&world, Host::Parley, &happens);
    hooks[1].as_object_mut().unwrap().remove("reused");
    world.hooks(Host::Parley, &hooks);
    let tokens = &world.events(Host::Parley, SESSION)[1]["tokens"];
    assert_eq!(tokens, &json!({"input": 20, "output": 3}));
}
