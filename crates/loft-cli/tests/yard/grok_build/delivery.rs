//! How a session of each client reaches the page server: its start joins it, each of its hooks posts
//! what waits, and what could not be posted reaches it later, in order and once.

use std::fs;
use std::process::Stdio;

use serde_json::{Value, json};

use super::activity::{all, key, log, served};
use super::native::{BOTH, Client, Tool};
use super::{HOOK, open, queued, reply, root, state, state_path, stopped, told};
use crate::common::served::{Served, free_port};
use crate::common::yard::events::posted_log;
use crate::common::yard::{ASK, EPOCH_TEXT, Yard, document};
use crate::common::{stderr, stdout};

const CODE: &str = "src/lib.rs";

#[test]
fn a_start_joins_the_running_page_server_as_the_client_s_own_caller() {
    for client in BOTH {
        let (yard, _served) = served();
        let before = yard.home_file("server.json");
        reply(&yard, &client.start(&yard, "s2"));
        assert_eq!(yard.home_file("server.json"), before);
        let heard = yard.home_file("sessions.json");
        assert_eq!(heard[key(client, "s2")], EPOCH_TEXT, "{heard}");
        assert!(heard.get("s2").is_none(), "{heard}");
        assert_eq!(yard.home_file("trees.json")["trees"], json!([root(&yard)]));
    }
}

/// Stops the page server a hook started, whatever the test comes to.
pub struct Started(pub Yard);

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.run(&["stop"]);
    }
}

#[test]
fn a_start_with_no_page_server_starts_one_unless_the_person_stopped_it() {
    for client in BOTH {
        let yard = Started(Yard::new());
        let yard = &yard.0;
        yard.write("s1", ASK, &[]);
        let port = free_port();
        let start = |session| {
            let port = port.to_string();
            let args = ["hook", "--provider", "grok-build", "--port", &port];
            let output = yard.run_with(&args, &client.start(yard, session).to_string());
            assert!(output.status.success(), "{}", stderr(&output));
            document("hook", &output)["hookOutput"].clone()
        };
        let reply = start("s2");
        assert_eq!(yard.home_file("server.json")["port"], port, "{client:?}");
        if client == Client::Window {
            let context = reply["additional_context"].as_str().unwrap();
            assert!(context.contains(&format!("127.0.0.1:{port}")), "{context}");
        }
        stopped(yard);
        start("s3");
        let home = yard.scratch.home().join(".yard");
        assert!(home.join("paused.json").exists(), "the stop was lifted");
        assert!(!loft_ports::lock::is_held(&home.join("server.lock")).unwrap());
        assert!(yard.home_file("sessions.json")[key(client, "s3")].is_string());
    }
}

#[test]
fn events_that_waited_for_a_page_server_reach_it_in_order_and_a_lost_answer_doubles_none() {
    for client in BOTH {
        let yard = open();
        let read = Tool::Reads(CODE);
        all(
            &yard,
            &[
                client.start(&yard, "s2"),
                client.prompt(&yard, "s2", "turn-one"),
                client.begins(&yard, "s2", "one", read),
            ],
        );
        let waiting = state(&yard, client.host(), "s2");
        assert_eq!(waiting["events"].as_array().unwrap().len(), 2);
        fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
        let _served = Served::start(&yard, &[]);
        reply(&yard, &client.ends(&yard, "s2", "one", read, false));
        let whole = ["turn.start", "tool.start one", "tool.end one"];
        assert_eq!(told(&log(&yard, client)), whole, "{client:?}");
        // The page server kept a batch whose answer the hook never saw, which it sends again.
        let mut lost = state(&yard, client.host(), "s2");
        assert_eq!(lost["in_flight"], json!([]));
        lost["in_flight"] = waiting["events"].clone();
        fs::write(state_path(&yard, client.host(), "s2"), lost.to_string()).unwrap();
        reply(&yard, &client.stop(&yard, "s2", "turn-one"));
        let after = [&whole[..], &["turn.end"]].concat();
        assert_eq!(told(&log(&yard, client)), after, "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
        assert_eq!(
            yard.home_file("sessions.json")[key(client, "s2")],
            EPOCH_TEXT
        );
    }
}

#[test]
fn hooks_that_run_at_once_keep_every_event_once() {
    for client in BOTH {
        let (yard, _served) = served();
        reply(&yard, &client.start(&yard, "s2"));
        let files: Vec<_> = (0..8)
            .map(|at| {
                let call = format!("call-{at}");
                let hook = client.begins(&yard, "s2", &call, Tool::Reads(CODE));
                let path = yard.scratch.home().join(format!("{call}.json"));
                fs::write(&path, hook.to_string()).unwrap();
                path
            })
            .collect();
        // Each command installs the git simulator again, which the page server reads as it takes an
        // event: every one is made ready before the first runs.
        let ready: Vec<_> = files
            .iter()
            .map(|path| {
                let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
                command.arg("yard").args(HOOK).arg("--input").arg(path);
                command.args(["--format", "json"]).stdout(Stdio::piped());
                command.stderr(Stdio::piped());
                command
            })
            .collect();
        let running: Vec<_> = (ready.into_iter())
            .map(|mut command| command.spawn().unwrap())
            .collect();
        for child in running {
            let output = child.wait_with_output().unwrap();
            assert!(output.status.success(), "{}", stderr(&output));
            assert!(stdout(&output).contains("handled"));
        }
        reply(&yard, &client.stop(&yard, "s2", "turn-one"));
        let mut calls: Vec<String> = (log(&yard, client).iter())
            .filter(|event| event["kind"] == "tool.start")
            .map(|event| event["call"].as_str().unwrap().to_owned())
            .collect();
        calls.sort();
        let expected: Vec<String> = (0..8).map(|at| format!("call-{at}")).collect();
        let waiting = told(&queued(&yard, client.host(), "s2"));
        assert_eq!(calls, expected, "{client:?}: {waiting:?} still waits");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}

/// A tool call's start of `session` of `client`, `call`, under the event id `id`.
fn started(yard: &Yard, client: Client, session: &str, call: &str, id: &str) -> Value {
    json!({"host": client.host(), "session": session, "dir": root(yard), "at": EPOCH_TEXT,
        "kind": "tool.start", "tool": "Read", "call": call, "eventId": id})
}

/// Makes `batch` the one `client`'s session `s2` posted last, whose answer it never had.
fn unanswered(yard: &Yard, client: Client, batch: &[Value]) {
    let mut state = state(yard, client.host(), "s2");
    state["in_flight"] = json!(batch);
    fs::write(state_path(yard, client.host(), "s2"), state.to_string()).unwrap();
}

#[test]
fn a_receipt_that_rejects_part_of_a_batch_leaves_the_rest_of_it_for_the_next_hook_in_order() {
    for client in BOTH {
        let (yard, _served) = served();
        let read = Tool::Reads(CODE);
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        // The page server cannot write this log, and says so of the events that go to it.
        let blocked = key(client, "blocked");
        let log_path = yard.scratch.home().join(".yard/events");
        let log_path = log_path.join(format!("{blocked}.jsonl"));
        fs::create_dir(&log_path).unwrap();
        let of = |session, call, id| started(&yard, client, session, call, id);
        let rejected = [of("blocked", "two", "id-2"), of("blocked", "four", "id-4")];
        let [two, four] = &rejected;
        let batch = [
            of("s2", "one", "id-1"),
            two.clone(),
            of("s2", "three", "id-3"),
            four.clone(),
        ];
        unanswered(&yard, client, &batch);
        reply(&yard, &client.begins(&yard, "s2", "five", read));
        let taken = ["turn.start", "tool.start one", "tool.start three"];
        assert_eq!(told(&log(&yard, client)), taken, "{client:?}");
        let left = state(&yard, client.host(), "s2");
        assert_eq!(left["in_flight"], json!(rejected), "{client:?}");
        assert_eq!(
            told(left["events"].as_array().unwrap()),
            ["tool.start five"]
        );
        fs::remove_dir(&log_path).unwrap();
        reply(&yard, &client.ends(&yard, "s2", "five", read, false));
        let whole = [&taken[..], &["tool.start five", "tool.end five"]].concat();
        assert_eq!(told(&log(&yard, client)), whole, "{client:?}");
        let late = posted_log(&yard, &blocked);
        let ids: Vec<&Value> = late.iter().map(|event| &event["eventId"]).collect();
        assert_eq!(ids, ["id-2", "id-4"], "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}

#[test]
fn an_event_the_page_server_can_never_take_is_let_go_and_counted_and_holds_no_other_back() {
    for client in BOTH {
        let (yard, _served) = served();
        let read = Tool::Reads(CODE);
        reply(&yard, &client.start(&yard, "s2"));
        let of = |call, id| started(&yard, client, "s2", call, id);
        unanswered(&yard, client, &[of("one", "id-1")]);
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        // The one id for another event, and an event that is none.
        let batch = [of("another", "id-1"), json!({"n": 1}), of("two", "id-2")];
        unanswered(&yard, client, &batch);
        reply(&yard, &client.begins(&yard, "s2", "three", read));
        let events = log(&yard, client);
        let whole = [
            "tool.start one",
            "turn.start",
            "tool.start two",
            "tool.start three",
        ];
        assert_eq!(told(&events), whole, "{client:?}");
        let dropped: Vec<&Value> = events.iter().map(|event| &event["dropped"]).collect();
        assert_eq!(json!(dropped), json!([null, null, null, 2]), "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}

#[test]
fn a_hook_kept_from_the_state_for_longer_than_a_post_may_take_still_keeps_its_event() {
    for client in BOTH {
        let yard = open();
        reply(&yard, &client.start(&yard, "s2"));
        // Other hooks of the session on a slow disk hold its state, one after another.
        let lock = state_path(&yard, client.host(), "s2").with_extension("lock");
        let held = loft_ports::lock::lock(&lock).unwrap();
        let hook = client.begins(&yard, "s2", "one", Tool::Reads(CODE));
        let path = yard.scratch.home().join("late.json");
        fs::write(&path, hook.to_string()).unwrap();
        let input = path.to_str().unwrap();
        let running = yard.spawn(&["hook", "--provider", "grok-build", "--input", input]);
        std::thread::sleep(std::time::Duration::from_millis(1400));
        drop(held);
        let output = running.wait_with_output().unwrap();
        assert!(output.status.success(), "{}", stderr(&output));
        let kept = queued(&yard, client.host(), "s2");
        assert_eq!(told(&kept), ["tool.start one"], "{client:?}");
    }
}
