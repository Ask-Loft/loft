//! How a session of each client reaches the page server: its start joins it, each of its hooks posts
//! what waits, and what could not be posted reaches it later, in order and once.

use std::fs;

use serde_json::{Value, json};

use super::activity::{all, key, log, served};
use super::native::{BOTH, Client, Tool};
use super::{open, queued, reply, root, state, state_path, stopped, told};
use crate::common::served::{Served, free_port};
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
struct Started(Yard);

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
        let running: Vec<_> = files
            .iter()
            .map(|path| {
                let path = path.to_str().unwrap();
                yard.spawn(&["hook", "--provider", "grok-build", "--input", path])
            })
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
        assert_eq!(calls, expected, "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}
