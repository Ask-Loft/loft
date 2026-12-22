//! Who a hook belongs to where its host's identities fall short: a subagent named without its type,
//! a call with no id it can be told by, and the events a command's guards must hear of an agent
//! that its adapter has yet to post.

use serde_json::{Value, json};

use super::hosts::{At, HOSTS, Happens, Host};
use super::world::{World, guarded};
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
pub fn identified(host: Host, mut hook: Value, id: Option<&str>) -> Value {
    let field = match host {
        Host::Codex | Host::GrokBuild => "tool_use_id",
        Host::GrokTerminal => "toolUseId",
        Host::Parley => "ref",
        Host::Claude => unreachable!("Claude Code names each of its calls"),
        Host::Copilot => unreachable!("its provider hears of no call"),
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

/// The blocks that leave the stage `build` for the stage `next`.
pub fn next_stage() -> Value {
    json!([
        {"id": "build", "kind": "stage", "title": "build", "goal": "build", "status": "done"},
        {"id": "next", "kind": "stage", "title": "next", "goal": "next", "status": "active"}
    ])
}

#[test]
fn a_subagent_that_ends_with_its_type_still_unknown_hands_unnamed_calls_back_to_the_main_agent() {
    for host in HOSTS {
        let world = World::new().working(host, SESSION, "build");
        let tree = world.tree();
        let main = at(&tree);
        let untyped = At {
            subagent: Some(("child", None)),
            ..main
        };
        let edit = |call| host.hook(main, Happens::Edits(call, &BOTH));
        let hooks = [
            host.hook(untyped, Happens::SubagentStarts),
            edit("one"),
            host.hook(untyped, Happens::SubagentEnds),
            edit("two"),
        ];
        let answers = world.hooks(host, &hooks);
        let stopped: Vec<bool> = answers.iter().map(|a| host.stops(&a["reply"])).collect();
        assert_eq!(stopped, [false, false, false, true], "{host:?}");
        let events = world.events(host, SESSION);
        assert_eq!(
            judgments(&events),
            [("spec-and-code-in-one-edit", "refused")],
            "{host:?}"
        );
    }
}

#[test]
fn an_edit_of_spec_no_id_tells_apart_moves_its_agent_to_spec_once_git_finds_the_change() {
    // The files edited, whether git then finds `spec/` changed, and whether the agent is then in
    // `spec`, so that it cannot leave its stage. An edit refused moves it nowhere, whatever
    // changed `spec/` by the end of another call.
    let cases: [(&[&str], bool, bool); 3] = [
        (&BOTH[..1], true, true),
        (&BOTH[..1], false, false),
        (&BOTH, true, false),
    ];
    for host in HOSTS {
        for id in [None, Some(""), Some("  ")] {
            for (paths, changed, in_spec) in cases {
                assert_eq!(unnamed_edit(host, id, paths, changed), in_spec);
            }
        }
    }
}

/// Whether `host`'s main agent is in `spec` after an edit of `paths` by a call whose id is `id`,
/// where git finds `spec/` `changed` as the call ends. What git found is told whether or not the
/// agent's edit made it, and nothing names the call.
fn unnamed_edit(host: Host, id: Option<&str>, paths: &[&str], changed: bool) -> bool {
    let case = format!("{host:?} {id:?} {paths:?} {changed}");
    let mut world = World::new().working(host, SESSION, "build").specified();
    let tree = world.tree();
    let start = host.hook(at(&tree), Happens::Edits("x", paths));
    world.hooks(host, &[identified(host, start, id)]);
    if changed {
        world.git = world.git.clone().with(" M", BOTH[0]);
    }
    let end = host.hook(at(&tree), Happens::Edited("x"));
    world.hooks(host, &[identified(host, end, id)]);
    let events = world.events(host, SESSION);
    assert!(events.iter().all(|e| e.get("call").is_none()), "{case}");
    let mut found = events.iter().filter(|e| e["kind"] == "spec.state");
    assert_eq!(found.any(|e| e["changed"] == true), changed, "{case}");
    let starts = kinds(&events)
        .into_iter()
        .filter(|kind| *kind == "tool.start")
        .count();
    let in_spec = world.write_stages(host, SESSION, &next_stage());
    assert_eq!(starts, usize::from(in_spec), "{case}");
    in_spec
}

#[test]
fn a_write_that_fails_for_another_reason_than_a_guard_is_no_guard_s_refusal() {
    let host = Host::Parley;
    let world = World::new().working(host, SESSION, "build");
    let unknown = json!([{"id": "build", "kind": "stage", "status": "sideways"}]);
    let answer = world.write_answer(host, SESSION, &unknown);
    // Refused as invalid, which no guard decided.
    assert_eq!(answer["outcome"], "refused", "{answer}");
    assert_ne!(answer["errors"], json!(["guard"]), "{answer}");
    assert!(guarded(&answer).is_err(), "{answer}");
    replies(&world, host, &[Happens::Edits("one", &BOTH[..1])]);
    let answer = world.write_answer(host, SESSION, &next_stage());
    assert_eq!(guarded(&answer), Ok(true), "{answer}");
}

#[test]
fn a_command_s_guards_hear_only_the_events_its_own_host_s_adapter_holds() {
    let next = next_stage();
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

#[test]
fn a_session_id_no_hook_takes_selects_no_pending_events_for_a_command() {
    for host in [Host::GrokBuild, Host::GrokTerminal, Host::Codex] {
        let world = World::new().working(host, SESSION, "build");
        let happens = [Happens::SessionStarts, Happens::Edits("one", &BOTH[..1])];
        replies(&world, host, &happens);
        let held = world.pending(host, SESSION);
        assert_ne!(held[1], json!([]), "{host:?}: the edit waits");
        let machine = world.machine();
        let before = files(&machine);
        // Each leads to the state of that session as a path, and none is an id.
        let whole = machine.join(host.name()).join(SESSION);
        let up = format!("../{}/{SESSION}", host.name());
        let ids = [
            up.clone(),
            format!("./{SESSION}"),
            format!("{SESSION}/"),
            format!("missing/../{SESSION}"),
            whole.display().to_string(),
        ];
        for id in ids {
            assert_eq!(world.pending(host, &id), json!([[], []]), "{host:?}: {id}");
        }
        assert_eq!(
            files(&machine),
            before,
            "{host:?}: a command touched a state"
        );
    }
}

/// The paths of everything under `dir`.
fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let within = files.iter().filter(|path| path.is_dir());
    let within: Vec<_> = within.flat_map(|path| self::files(path)).collect();
    files.extend(within);
    files.sort();
    files
}
