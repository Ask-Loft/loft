//! What a session of each client leaves of its activity: its turns and its tool calls, each once
//! however often the runtime tells of it, and nothing of what was said, asked or given.

mod delivery;
mod denial;
pub mod usage;

use std::fs;

use serde_json::{Value, json};

use super::native::{CLIENTS, COMMIT, Client, all, refusal, time, waiting};
use super::{
    HOST, PROJECT_DIR, assert_refused, but, context, kept, kept_beside_activity, log, open, prompt,
    reply, root, run_under, start,
};
use crate::common::yard::events::{breaches, merged};
use crate::common::yard::{BRANCH, EPOCH_TEXT, Yard, block, document, on_head};
use crate::common::{Scratch, stderr};
use crate::yard::grok_build::activity::served;
use crate::yard::grok_build::native::Tool;
#[cfg(unix)]
use crate::yard::grok_build::privacy::Watched;
use crate::yard::grok_build::{CODE, SECRET, SPEC, keeps_none_of, refusing, state, told};

#[test]
fn a_prompt_starts_a_turn_and_a_stop_ends_it_with_the_calls_between_them() {
    for client in CLIENTS {
        let (yard, _served) = served();
        context(&yard, &client.start(&yard, "s2"));
        let runs = Tool::Runs("false");
        let edits = Tool::Replaces(CODE);
        all(
            &yard,
            &[
                client.prompt(&yard, "s2", 1, "SECRET words"),
                client.begins(&yard, "s2", "one", runs),
                client.ran(&yard, "s2", ("one", runs), &json!({})),
                client.begins(&yard, "s2", "two", edits),
                client.ran(&yard, "s2", ("two", edits), &json!({})),
                client.begins(&yard, "s2", "three", edits),
                client.failed(&yard, "s2", "three", edits),
                client.stop(&yard, "s2"),
            ],
        );
        let events = log(&yard, "s2");
        let whole = [
            "turn.start",
            "tool.start one",
            "tool.end one",
            "tool.start two",
            // The first edit of code with no approved plan is told of, once.
            "guard",
            "tool.end two",
            "tool.start three",
            "tool.end three",
            "turn.end",
        ];
        assert_eq!(told(&events), whole, "{client:?}");
        for event in events.iter().filter(|event| event["kind"] != "guard") {
            assert_eq!(event["host"], HOST, "{event}");
            assert_eq!(event["session"], "s2", "{event}");
            assert_eq!(event["dir"], root(&yard), "{event}");
            assert_eq!(event["turn"], time(1), "{event}");
            assert!(event["agent"].is_null(), "{event}");
        }
        // The runtime calls a command that failed a success, so its end says neither.
        let failed = [2, 5, 7].map(|at| events[at]["failed"].clone());
        assert_eq!(failed, [json!(null), json!(false), json!(true)]);
        assert_eq!(waiting(&yard), Vec::<Value>::new());
        keeps_none_of(&yard, &[SECRET, "false\"}", "exit code"]);
    }
}

#[test]
fn the_first_event_and_each_turn_s_start_declare_only_what_the_runtime_tells() {
    for client in CLIENTS {
        let yard = open();
        let runs = Tool::Runs("ls");
        all(
            &yard,
            &[
                client.begins(&yard, "s2", "one", runs),
                client.ran(&yard, "s2", ("one", runs), &json!({})),
                client.prompt(&yard, "s2", 2, "Go on"),
                client.stop(&yard, "s2"),
                client.prompt(&yard, "s2", 3, "Go on"),
            ],
        );
        let events = waiting(&yard);
        let described: Vec<bool> = (events.iter())
            .map(|event| event["adapter"].is_object())
            .collect();
        assert_eq!(described, [true, false, true, false, true], "{client:?}");
        for at in [0, 2, 4] {
            assert_eq!(
                events[at]["adapter"]["capabilities"],
                json!({"events": ["turn.start", "turn.end", "request", "tool.start", "tool.end"],
                    "usage": ["input", "cacheRead", "cacheWrite", "output"],
                    "nativeQuestions": false, "nativePlans": false, "taskMirroring": false,
                    "consults": true})
            );
        }
        for event in &events {
            for absent in ["tokens", "model", "usageSource"] {
                assert!(event.get(absent).is_none(), "{event}");
            }
        }
    }
}

#[test]
fn a_denied_call_ends_as_failed_once_and_no_later_report_of_it_lifts_the_refusal() {
    for client in CLIENTS {
        let mut yard = refusing(open());
        all(&yard, &[client.prompt(&yard, "s2", 1, "Go on")]);
        let commit = client.begins(&yard, "s2", "one", COMMIT);
        refusal(&reply(&yard, &commit));
        let events = waiting(&yard);
        let mut kinds = told(&events);
        kinds.sort_unstable();
        assert_eq!(
            kinds,
            ["guard", "tool.end one", "tool.start one", "turn.start"]
        );
        let end = events.iter().find(|event| event["kind"] == "tool.end");
        assert_eq!(end.unwrap()["failed"], true);
        // Whatever comes of it again, though nothing is staged by then that a guard would refuse.
        refusal(&reply(&yard, &commit));
        yard.git = on_head(BRANCH);
        let words = refusal(&reply(&yard, &commit));
        assert!(
            !words.is_empty() && !words.contains("git commit"),
            "{words}"
        );
        all(
            &yard,
            &[
                client.ran(&yard, "s2", ("one", COMMIT), &json!({})),
                client.failed(&yard, "s2", "one", COMMIT),
            ],
        );
        refusal(&reply(&yard, &commit));
        assert_eq!(waiting(&yard), events, "{client:?}");
        // The next turn's call of that id is another.
        all(
            &yard,
            &[
                client.prompt(&yard, "s2", 2, "Go on"),
                commit.clone(),
                client.ran(&yard, "s2", ("one", COMMIT), &json!({})),
            ],
        );
        let after = told(&waiting(&yard)).split_off(events.len());
        let whole = ["turn.end", "turn.start", "tool.start one", "tool.end one"];
        assert_eq!(after, whole, "{client:?}");
    }
}

#[test]
fn a_call_told_of_again_in_its_turn_leaves_one_start_and_one_end() {
    for client in CLIENTS {
        let mut yard = open();
        yard.git = yard.git.with_config("loft.guards", "warn");
        let edits = Tool::Writes(CODE);
        let begins = client.begins(&yard, "s2", "one", edits);
        let ran = client.ran(&yard, "s2", ("one", edits), &json!({}));
        let failed = client.failed(&yard, "s2", "one", edits);
        let prompt = client.prompt(&yard, "s2", 1, "Go on");
        all(
            &yard,
            &[prompt.clone(), prompt, begins.clone(), begins.clone()],
        );
        let started = ["turn.start", "tool.start one", "guard"];
        assert_eq!(told(&waiting(&yard)), started, "{client:?}");
        all(&yard, &[ran.clone(), ran.clone(), failed, begins, ran]);
        let stop = client.stop(&yard, "s2");
        all(&yard, &[stop.clone(), stop]);
        let events = waiting(&yard);
        let whole = [&started[..], &["tool.end one", "turn.end"]].concat();
        assert_eq!(told(&events), whole, "{client:?}");
        assert_eq!(events[3]["failed"], false, "the first end stands");
    }
}

#[test]
fn a_call_let_through_first_and_refused_when_told_of_again_is_refused_and_ends_as_failed() {
    for client in CLIENTS {
        let yard = open();
        let commit = client.begins(&yard, "s2", "one", COMMIT);
        all(&yard, std::slice::from_ref(&commit));
        let yard = refusing(yard);
        refusal(&reply(&yard, &commit));
        let events = waiting(&yard);
        assert_eq!(told(&events)[0], "tool.start one");
        let mut rest = told(&events)[1..].to_vec();
        rest.sort_unstable();
        assert_eq!(rest, ["guard", "tool.end one"], "{client:?}");
        refusal(&reply(&yard, &commit));
        assert_eq!(waiting(&yard), events, "{client:?}");
    }
}

#[test]
fn a_turn_the_person_interrupts_ends_as_the_next_prompt_or_the_session_s_end_comes() {
    for client in CLIENTS {
        let yard = open();
        // The runtime runs no `Stop` for it. One that comes with no turn under way ends none.
        all(
            &yard,
            &[
                client.stop(&yard, "s2"),
                client.prompt(&yard, "s2", 1, "Go on"),
                client.prompt(&yard, "s2", 2, "Go on"),
                client.session_end(&yard, "s2"),
                client.stop(&yard, "s2"),
                client.session_end(&yard, "s2"),
            ],
        );
        let events = waiting(&yard);
        let turns = events.iter().map(|event| [&event["kind"], &event["turn"]]);
        let [one, two] = [1, 2].map(|at| json!(time(at)));
        let [starts, ends] = ["turn.start", "turn.end"].map(|kind| json!(kind));
        let whole = [
            [&starts, &one],
            [&ends, &one],
            [&starts, &two],
            [&ends, &two],
        ];
        assert!(turns.eq(whole), "{client:?}: {events:?}");
    }
}

#[test]
fn a_prompt_whose_time_is_no_time_starts_a_turn_with_no_name_and_keeps_nothing_of_it() {
    for client in CLIENTS {
        let yard = open();
        for at in [json!("SECRET"), json!(""), json!("1"), json!(3)] {
            let prompt = client.prompt(&yard, "s2", 1, "Go on");
            all(
                &yard,
                &[but(&prompt, "timestamp", at), client.stop(&yard, "s2")],
            );
        }
        let events = waiting(&yard);
        assert_eq!(told(&events), ["turn.start", "turn.end"].repeat(4));
        assert!(
            events.iter().all(|event| event["turn"].is_null()),
            "{events:?}"
        );
    }
}

#[test]
fn two_prompts_with_the_same_invalid_time_do_not_share_a_turn() {
    let yard = open();
    let prompt = CLIENTS[0].prompt(&yard, "s2", 1, "Go on");
    let prompt = but(&prompt, "timestamp", "1");
    all(&yard, &[prompt.clone(), prompt]);
    assert_eq!(
        told(&waiting(&yard)),
        ["turn.start", "turn.end", "turn.start"]
    );
}

/// A stage of session `s2` with an active task of its own and active ones of another session and of
/// the same id under another host.
fn assigned(yard: &Yard) {
    let task = |id: &str, host: &str, session: &str| {
        json!({"id": id, "kind": "task", "stage": "build", "title": id, "state": "active",
            "assignee": {"host": host, "session": session}})
    };
    let batch = json!([
        {"id": "build", "kind": "stage", "title": "Build", "status": "active"},
        task("own", HOST, "s2"),
        task("other", HOST, "s3"),
        task("foreign", "codex", "s2"),
    ]);
    let written = yard.write("s2", &batch.to_string(), &["--host", HOST]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// The state of each task of [`assigned`], its own first.
fn states(yard: &Yard) -> [String; 3] {
    let read = yard.read("reader", &[]);
    ["own", "other", "foreign"].map(|id| {
        let body = &block(&read, id)["version"]["body"];
        body["state"].as_str().unwrap().to_owned()
    })
}

#[test]
fn a_session_s_end_ends_its_turn_and_returns_its_active_tasks_to_open() {
    for client in CLIENTS {
        let yard = open();
        assigned(&yard);
        let shell = Tool::Runs("ls");
        all(
            &yard,
            &[
                client.prompt(&yard, "s2", 1, "Go on"),
                client.begins(&yard, "s2", "one", shell),
                client.stop(&yard, "s2"),
                client.prompt(&yard, "s2", 2, "Go on"),
            ],
        );
        // Neither a turn's end nor a subagent's end of the session is the main agent's.
        let end = client.session_end(&yard, "s2");
        all(&yard, &[merged(end.clone(), &json!({"agent_id": "child"}))]);
        assert_eq!(states(&yard), ["active"; 3], "{client:?}");
        all(&yard, std::slice::from_ref(&end));
        assert_eq!(states(&yard), ["open", "active", "active"], "{client:?}");
        let whole = [
            "turn.start",
            "tool.start one",
            "turn.end",
            "turn.start",
            "turn.end",
        ];
        assert_eq!(told(&waiting(&yard)), whole, "{client:?}");
        let revision = yard.read("reader", &[])["revision"].clone();
        all(&yard, &[end]);
        assert_eq!(yard.read("reader", &[])["revision"], revision);
        assert_eq!(told(&waiting(&yard)), whole, "{client:?}");
        // The same id under another host, and another session, begin with nothing.
        all(&yard, &[client.begins(&yard, "s3", "one", shell)]);
        assert_eq!(told(&waiting(&yard)), whole, "{client:?}");
    }
}

#[test]
fn a_session_whose_directory_left_loft_is_served_there_only_for_the_work_it_still_has() {
    for client in CLIENTS {
        let yard = open();
        assigned(&yard);
        let outside = Scratch::empty();
        let outside = json!(outside.0.canonicalize().unwrap());
        let there = |hook: Value| but(&hook, "cwd", outside.clone());
        // Its stage and its task lie in the tree it left.
        all(
            &yard,
            &[
                client.prompt(&yard, "s2", 1, "Go on"),
                there(client.session_end(&yard, "s2")),
            ],
        );
        assert_eq!(told(&waiting(&yard)), ["turn.start", "turn.end"]);
        assert_eq!(states(&yard), ["open", "active", "active"], "{client:?}");
        // A session with no work of its own is no one's there.
        let work = [
            client.prompt(&yard, "s4", 1, "Go on"),
            client.begins(&yard, "s4", "one", COMMIT),
            client.session_end(&yard, "s4"),
        ];
        all(&yard, &work.map(there));
        assert_eq!(state(&yard, HOST, "s4"), Value::Null);
    }
}

#[test]
fn a_session_s_end_in_a_directory_that_is_gone_frees_nothing_until_one_that_exists_is_named() {
    for client in CLIENTS {
        for returns in [true, false] {
            let yard = open();
            assigned(&yard);
            let gone = yard.scratch.0.join("gone");
            let there = |hook: Value| but(&hook, "cwd", json!(gone));
            fs::create_dir(&gone).unwrap();
            all(&yard, &[there(client.prompt(&yard, "s2", 1, "Go on"))]);
            fs::remove_dir(&gone).unwrap();
            let before = kept(&yard);
            let end = there(client.session_end(&yard, "s2"));
            // Neither the project it lay in nor the tree `loft` runs in stands in for it.
            let project = root(&yard);
            for variables in [&[][..], &[(PROJECT_DIR, project.as_str())]] {
                assert_refused(&run_under(&yard, &end, variables), "gone");
            }
            assert_eq!(kept(&yard), before, "{client:?}");
            assert_eq!(states(&yard), ["active"; 3], "{client:?}");
            assert_eq!(told(&waiting(&yard)), ["turn.start"], "{client:?}");
            // The directory comes back, or the session ends in another of its branch.
            if returns {
                fs::create_dir(&gone).unwrap();
                all(&yard, &[end]);
            } else {
                all(&yard, &[client.session_end(&yard, "s2")]);
            }
            assert_eq!(states(&yard), ["open", "active", "active"], "{client:?}");
            assert_eq!(told(&waiting(&yard)), ["turn.start", "turn.end"]);
        }
    }
}

#[test]
fn a_served_prompt_is_told_of_with_no_read_no_context_and_nothing_of_its_words() {
    let yard = open();
    context(&yard, &start(&yard, "s2"));
    let before = kept_beside_activity(&yard);
    for words in ["SECRET words", "", "Tell me about it.\nUse Yard\nSECRET"] {
        assert_eq!(reply(&yard, &prompt(&yard, "s2", words)), json!({}));
        assert_eq!(kept_beside_activity(&yard), before, "{words:?}");
        keeps_none_of(&yard, &[SECRET, "Use Yard"]);
    }
    assert_eq!(told(&waiting(&yard)), ["turn.start"], "the one prompt");
}

#[test]
fn no_transcript_result_error_or_unknown_field_reaches_a_reply_or_what_yard_keeps() {
    for client in CLIENTS {
        let yard = refusing(open());
        let path = Tool::Writes("spec/SECRET.yaml");
        let hooks = [
            client.prompt(&yard, "s2", 1, SECRET),
            client.begins(&yard, "s2", "one", Tool::Runs("cat SECRET > SECRET-file")),
            client.ran(&yard, "s2", ("one", COMMIT), &json!({"SECRET": "SECRET"})),
            client.begins(&yard, "s2", "two", path),
            client.failed(&yard, "s2", "two", path),
            client.begins(&yard, "s2", "three", Tool::Runs("git commit -m SECRET")),
            client.stop(&yard, "s2"),
            client.session_end(&yard, "s2"),
        ];
        let more = json!({"SECRET": {"SECRET": 1}, "finalMessage": SECRET, "error": SECRET,
            "user_email": "SECRET@example.com", "traceparent": SECRET});
        for hook in hooks {
            let output = super::run_under(&yard, &merged(hook, &more), &[]);
            assert!(output.status.success());
            let said = document("hook", &output).to_string();
            assert!(!said.contains(SECRET), "{said}");
            assert_eq!(stderr(&output), "");
        }
        assert_eq!(told(&waiting(&yard)).len(), 9, "{client:?}");
        keeps_none_of(&yard, &[SECRET]);
    }
}

#[cfg(unix)]
#[test]
fn no_hook_of_a_session_s_work_opens_the_transcript_it_names() {
    let yard = open();
    let watched = Watched::at(yard.scratch.home().join("transcript.jsonl"));
    let named = json!({"transcript_path": watched.path, "transcriptPath": watched.path});
    let client = CLIENTS[0];
    let runs = Tool::Runs("ls");
    for hook in [
        client.start(&yard, "s2"),
        client.prompt(&yard, "s2", 1, "Go on"),
        client.begins(&yard, "s2", "one", runs),
        client.ran(&yard, "s2", ("one", runs), &json!({})),
        client.begins(&yard, "s2", "two", runs),
        client.failed(&yard, "s2", "two", runs),
        client.stop(&yard, "s2"),
        client.session_end(&yard, "s2"),
    ] {
        reply(&yard, &merged(hook, &named));
    }
    assert_eq!(told(&waiting(&yard)).len(), 6, "each was taken in");
    assert!(!watched.was_read(), "the transcript was opened");
}

/// The breaches and the kinds a session comes to whose every hook was sent by `client`.
fn whole(client: Client) -> (Vec<(String, String)>, Vec<Value>) {
    let yard = refusing(open());
    let edit = Tool::Writes(SPEC);
    all(
        &yard,
        &[
            client.prompt(&yard, "s2", 1, "Go on"),
            client.begins(&yard, "s2", "one", edit),
            client.ran(&yard, "s2", ("one", edit), &json!({})),
        ],
    );
    refusal(&reply(&yard, &client.begins(&yard, "s2", "two", COMMIT)));
    all(
        &yard,
        &[client.stop(&yard, "s2"), client.session_end(&yard, "s2")],
    );
    let mut events = waiting(&yard);
    for event in &mut events {
        assert_eq!(event["at"], EPOCH_TEXT);
        let fields = event.as_object_mut().unwrap();
        fields.remove("eventId");
        fields.remove("dir");
    }
    (breaches(&events), events)
}

#[test]
fn the_two_clients_of_the_one_runtime_come_to_the_same_activity_and_judgments() {
    let [cli, code] = CLIENTS.map(whole);
    assert_eq!(cli, code);
    assert_eq!(cli.0.len(), 1);
}
