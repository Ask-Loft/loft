//! The scenarios every host is held to alike where each agent is named, Claude Code's two paths
//! among them: the same edits, commits and turn ends judged alike at each level, the same calls
//! classed alike, each caller briefed and read as its own, nothing of what was said kept, and
//! what only one of Claude Code's paths tells recorded once.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::actor::identity::session_key;

use super::hosts::{At, Happens, Host, NAMING};
use super::world::World;
use super::{SESSION, at, judgments, kinds, replies, told};

const SPEC: &str = "spec/shelf.yaml";
const CODE: &str = "src/lib.rs";

/// The rules broken with their responses, whether each hook stopped what it began, and how many
/// times the main agent's turn ended, as `host` comes to them at `level`.
type Verdicts = (Vec<(String, String)>, Vec<bool>, usize);

fn verdicts(host: Host, level: &str) -> Verdicts {
    let mut world = World::new().working(host, SESSION, "build");
    world.git = [SPEC, CODE].iter().fold(
        world.git.clone().with_config("loft.guards", level),
        |git, path| git.with("M ", path),
    );
    let replies = replies(
        &world,
        host,
        &[
            Happens::Prompt("Go on"),
            // This edit moves the agent to `spec`, which only its events tell.
            Happens::Edits("call-one", &[SPEC]),
            Happens::Edits("call-two", &[CODE]),
            Happens::Runs("call-three", "git commit -m both"),
            Happens::TurnEnds,
            Happens::TurnEnds,
        ],
    );
    let events = world.events(host, SESSION);
    let rules = judgments(&events);
    let rules = rules
        .into_iter()
        .map(|(rule, response)| (rule.to_owned(), response.to_owned()));
    let ended = events
        .iter()
        .filter(|event| event["kind"] == "turn.end" && event["agent"].is_null());
    let stopped = replies.iter().map(|reply| host.stops(reply)).collect();
    (rules.collect(), stopped, ended.count())
}

#[test]
fn claude_code_s_edits_commits_and_turn_ends_are_judged_as_every_host_s_at_each_level() {
    for (level, response) in [
        ("enforce", "refused"),
        ("warn", "told"),
        ("record", "recorded"),
    ] {
        let [codex, parley, claude] = NAMING.map(|host| verdicts(host, level));
        assert_eq!(claude, codex, "at {level}");
        assert_eq!(parley, codex, "at {level}");
        let (rules, stopped, ended) = claude;
        let names: Vec<&str> = rules.iter().map(|(rule, _)| rule.as_str()).collect();
        let held = level == "enforce";
        let mut expected = vec![
            "code-in-spec",
            "spec-and-code-in-one-commit",
            "turn-end-in-spec",
        ];
        if !held {
            // A turn no guard holds open ends, and its second end is judged again.
            expected.push("turn-end-in-spec");
        }
        assert_eq!(names, expected, "at {level}");
        assert!(
            rules.iter().all(|(_, given)| given == response),
            "at {level}: {rules:?}"
        );
        assert_eq!(
            stopped,
            [false, false, held, held, held, false],
            "at {level}"
        );
        assert_eq!(
            ended,
            if held { 1 } else { 2 },
            "a turn held open has not ended"
        );
    }
}

/// What each `tool.start` of `host`'s says it consults: its `loft` subcommands, reads and edits.
fn consulted(host: Host) -> Vec<Value> {
    let world = World::new();
    let happens = [
        Happens::Prompt("Go on"),
        Happens::Runs("call-one", "loft check && cat spec/a.yaml src/b.rs"),
        Happens::Ends("call-one", Some(false), "fine"),
        Happens::Edits("call-two", &[CODE]),
        Happens::Edited("call-two"),
        Happens::Edits("call-three", &[SPEC]),
        Happens::Edited("call-three"),
        Happens::TurnEnds,
    ];
    world.hooks(host, &told(&world, host, &happens));
    let events = world.events(host, SESSION);
    let starts = events.iter().filter(|event| event["kind"] == "tool.start");
    let consults = starts.map(|start| {
        json!({"call": start["call"], "loft": start["loft"], "reads": start["reads"],
            "edits": start["edits"]})
    });
    consults.collect()
}

#[test]
fn equivalent_tool_calls_of_each_host_are_classed_as_the_same_reads_and_edits() {
    let [codex, parley, claude] = NAMING.map(consulted);
    assert_eq!(
        codex,
        [
            json!({"call": "call-one", "loft": ["check"], "reads": ["spec", "code"], "edits": null}),
            json!({"call": "call-two", "loft": null, "reads": null, "edits": ["code"]}),
            json!({"call": "call-three", "loft": null, "reads": null, "edits": ["spec"]}),
        ]
    );
    assert_eq!(parley, codex);
    assert_eq!(claude, codex);
}

#[test]
fn hosts_that_share_a_session_id_with_claude_code_are_each_briefed_as_their_own_caller() {
    let stage = |host: Host| format!("work-in-{}", host.name());
    let world = NAMING.into_iter().fold(World::new(), |world, host| {
        world.working(host, SESSION, &stage(host))
    });
    for host in NAMING {
        let reply = &replies(&world, host, &[Happens::SessionStarts])[0];
        let context = host.context(reply).unwrap();
        assert!(
            context.contains(&format!("Your working stage: `{}`", stage(host))),
            "{context}"
        );
        for other in NAMING.into_iter().filter(|other| *other != host) {
            let theirs = format!("Your working stage: `{}`", stage(other));
            assert!(!context.contains(&theirs), "{host:?}: {context}");
        }
    }
    // Each briefing is recorded as its own caller's last read.
    let read: Value =
        serde_json::from_slice(&fs::read(world.machine().join("last-read.json")).unwrap()).unwrap();
    let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
    assert_eq!(logs.len(), 1, "{read}");
    for host in NAMING {
        assert_eq!(logs[0][&session_key(host.name(), SESSION)], 3, "{read}");
    }
}

/// Every file under `dir`, read as text where it is.
fn texts(dir: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                texts(&path)
            } else {
                let text = fs::read_to_string(&path).unwrap_or_default();
                vec![(path.display().to_string(), text)]
            }
        })
        .collect()
}

#[test]
fn nothing_claude_code_reports_of_a_prompt_or_a_tool_s_arguments_or_result_is_kept_or_posted() {
    let world = World::new().working(Host::Claude, SESSION, "build");
    let mut hooks = told(
        &world,
        Host::Claude,
        &[
            Happens::Prompt("SECRET-PROMPT"),
            Happens::Runs("call-one", "echo SECRET-ARGUMENT > SECRET-FILE"),
            Happens::Ends("call-one", Some(true), "SECRET-RESULT"),
            Happens::Edits("call-two", &["spec/SECRET-PATH.yaml"]),
            Happens::Runs("call-three", "cat spec/SECRET-READ.yaml"),
            Happens::TurnEnds,
        ],
    );
    for hook in &mut hooks {
        if hook["command"].is_object() {
            hook["command"]["transcript"] = json!({"nested": ["SECRET-NATIVE"]});
        }
    }
    world.hooks(Host::Claude, &hooks);
    let events = world.events(Host::Claude, SESSION);
    // The edit under `spec/` holds the turn open.
    assert_eq!(
        kinds(&events),
        [
            "turn.start",
            "tool.start",
            "tool.end",
            "tool.start",
            "tool.start",
            "guard"
        ]
    );
    let edits = &events[3];
    assert_eq!(edits["edits"], json!(["spec"]), "{edits}");
    // What the page server keeps of the session, in the tree and on the machine, and what the
    // adapter keeps between hooks.
    let kept = [world.machine(), world.tree().join(".yard")].map(|dir| texts(&dir));
    for (path, text) in kept.iter().flatten() {
        assert!(!text.contains("SECRET"), "{path}: {text}");
    }
    let log = world.machine().join("events");
    assert!(
        texts(&log)
            .iter()
            .any(|(_, text)| text.contains("tool.start")),
        "{log:?}"
    );
}

#[test]
fn with_the_mod_running_each_plan_change_answer_and_breach_is_recorded_once() {
    let mut world = World::new()
        .specified()
        .working(Host::Claude, SESSION, "build");
    world.git = world.git.clone().with(" M", SPEC);
    let tree = world.tree();
    let main = at(&tree);
    let planning = At {
        planning: true,
        ..main
    };
    let hooks = [
        (planning, Happens::Prompt("Plan it")),
        (planning, Happens::Runs("call-one", "ls")),
        (planning, Happens::Ends("call-one", Some(false), "fine")),
        (main, Happens::TurnEnds),
        (main, Happens::Prompt("Build it")),
        (main, Happens::Edits("call-two", &[SPEC])),
        (main, Happens::Edits("call-three", &[CODE])),
        (main, Happens::TurnEnds),
    ];
    let hooks = hooks.map(|(at, happens)| Host::Claude.hook(at, happens));
    world.hooks(Host::Claude, &hooks);
    let events = world.events(Host::Claude, SESSION);
    let count = |kind: &str| events.iter().filter(|event| event["kind"] == kind).count();
    assert_eq!(count("plan.start"), 1, "{events:?}");
    assert_eq!(count("plan.end"), 1, "{events:?}");
    assert_eq!(count("spec.state"), 1, "{events:?}");
    let guards = judgments(&events);
    assert_eq!(
        guards,
        [("code-in-spec", "refused"), ("turn-end-in-spec", "refused")]
    );
    assert_eq!(count("tool.start"), 3, "{events:?}");
    assert_eq!(count("turn.start"), 2, "{events:?}");
}

#[test]
fn a_batch_the_mod_sends_again_comes_to_the_same_events_under_the_same_ids() {
    let world = World::new().working(Host::Claude, SESSION, "build");
    let tree = world.tree();
    let read = json!({"id": "again-1", "kind": "tool.start", "session": SESSION, "dir": tree,
        "at": "2026-01-01T00:00:00Z", "tool": "Read", "call": "call-one",
        "input": {"file_path": tree.join(SPEC)}});
    let request = json!({"id": "again-2", "kind": "request", "session": SESSION, "dir": tree,
        "at": "2026-01-01T00:00:01Z", "model": "a-model", "tokens": {"input": 3}, "dropped": 4});
    let batch =
        json!({"session": SESSION, "within": [read, request], "command": null, "after": []});
    world.hooks(Host::Claude, &[batch.clone(), batch]);
    let events = world.events(Host::Claude, SESSION);
    assert_eq!(
        kinds(&events),
        ["tool.start", "request", "tool.start", "request"]
    );
    assert!(
        events[0]["adapter"].is_object(),
        "the session's first event is described"
    );
    assert_eq!(events[0]["eventId"], "again-1");
    assert_eq!(events[1]["eventId"], "again-2");
    assert_eq!(events[1]["dropped"], 4);
    assert_eq!(events[0]["reads"], json!(["spec"]));
    assert_eq!(
        events[2..],
        events[..2],
        "the batch sent again comes to the same events"
    );
}
