//! What Yard Log holds of each client's agent: a question and a plan it sends, settled on the Yard
//! page and collected by `loft yard wait --heartbeat`, whose pending result keeps the submission
//! the agent's own; and the tasks assigned to it, returned to open as it ends or is interrupted.

use std::net::TcpListener;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use software_plant::Clock;

use super::activity::log;
use super::native::{BOTH, Client, Tool, merged};
use super::{open, reply, root, stopped, told, turns};
use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, BRANCH, Yard, block, document, name_server};

/// A question or a plan of the stage [`ASK`] opens, with the page's answer to it.
const SENT: [(&str, &str, &str); 2] = [
    (
        "q2",
        r#"[{"id": "q2", "kind": "question", "stage": "shape", "prompt": "Which spine?",
            "header": "Spine", "options": [{"label": "Red"}, {"label": "Blue"}]}]"#,
        r#"{"block": "q2", "labels": ["Blue"]}"#,
    ),
    (
        "how",
        r#"[{"id": "how", "kind": "plan", "stage": "shape", "title": "The plan",
            "markdown": "1. Order"}]"#,
        r#"{"block": "how", "verdict": "approved"}"#,
    ),
];

/// `loft yard wait --heartbeat` on `submission` by session `session` of `host` for at most
/// `timeout` seconds, and whether it exited 0.
fn wait(yard: &Yard, [host, session]: [&str; 2], submission: &str, timeout: &str) -> (bool, Value) {
    let output = yard.run(&[
        "wait",
        "--host",
        host,
        "--session",
        session,
        "--submission",
        submission,
        "--timeout",
        timeout,
        "--heartbeat",
    ]);
    (output.status.success(), document("wait", &output))
}

/// A repository whose clock `passes` from `seconds` after [`EPOCH`].
fn passing(yard: &mut Yard, seconds: u64) {
    yard.clock = Clock::fixed(EPOCH + seconds).passing();
}

#[test]
fn a_question_and_a_plan_of_either_client_are_settled_on_the_page_and_collected_by_a_wait() {
    for client in BOTH {
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
        let served = Served::start(&yard, &["--tree", &root(&yard)]);
        reply(&yard, &client.start(&yard, "s2"));
        let own = [client.host(), "s2"];
        for (id, batch, answer) in SENT {
            let sent = yard.write("s2", batch, &["--host", client.host(), "--send"]);
            let submission = sent["submission"].as_str().unwrap();
            let (_, pending) = wait(&yard, own, submission, "0");
            assert_eq!(pending["outcome"], "pending", "{client:?} {id}");
            let answer: Value = serde_json::from_str(answer).unwrap();
            let page = json!({"tree": root(&yard), "branch": BRANCH, "answers": [answer]});
            assert_eq!(served.post_as_page("/api/answer", &page).status, 200);
            let (_, settled) = wait(&yard, own, submission, "0");
            assert_eq!(settled["outcome"], "answered", "{client:?} {id}");
            assert_eq!(settled["takenUp"], false);
            assert_eq!(settled["blocks"][0]["id"], id);
        }
        let read = yard.read("s2", &["--host", client.host()]);
        assert_eq!(block(&read, "q2")["answer"]["labels"], json!(["Blue"]));
        assert_eq!(block(&read, "q2")["answer"]["channel"], "page");
        assert_eq!(block(&read, "how")["outcome"]["verdict"], "approved");
    }
}

#[test]
fn a_submission_stays_its_client_s_own_for_60_seconds_after_it_was_last_heard() {
    for client in BOTH {
        let mut yard = super::open();
        reply(&yard, &client.start(&yard, "s2"));
        let sent = yard.write("s2", SENT[0].1, &["--host", client.host(), "--send"]);
        let submission = sent["submission"].as_str().unwrap().to_owned();
        let own = [client.host(), "s2"];
        // The same id in the other client, and another session of this one, are other sessions.
        let other = BOTH.into_iter().find(|other| *other != client).unwrap();
        let others = [[other.host(), "s2"], [client.host(), "s3"]];
        let refused = |yard: &Yard| {
            for other in others {
                let (taken, answer) = wait(yard, other, &submission, "0");
                assert!(!taken, "{client:?}: {answer}");
                assert_eq!(answer["errors"][0]["kind"], "heard", "{client:?}");
            }
        };
        // The start itself was heard.
        yard.clock = Clock::fixed(EPOCH + 59);
        refused(&yard);
        // A wait far longer than the 60 seconds ends with the session just heard, at once able to
        // wait again.
        passing(&mut yard, 59);
        for ends in [59 + 540, 59 + 1080] {
            let (_, pending) = wait(&yard, own, &submission, "540");
            assert_eq!(pending["outcome"], "pending", "{client:?}");
            assert_eq!(pending["waited"], 540);
            assert_eq!(pending["takenUp"], false);
            yard.clock = Clock::fixed(EPOCH + ends + 59);
            refused(&yard);
            passing(&mut yard, ends);
        }
        yard.clock = Clock::fixed(EPOCH + 59 + 1080 + 60);
        let (taken, answer) = wait(&yard, others[0], &submission, "0");
        assert!(taken, "{client:?}: {answer}");
        assert_eq!(answer["takenUp"], true, "{client:?}: {answer}");
    }
}

/// A stage of `client`'s session `s2` with a task of its own that is active, one that is done, and
/// active ones of another session, of its subagent and of the same id in the other client.
fn assigned(client: Client) -> Yard {
    let yard = open();
    let other = BOTH.into_iter().find(|other| *other != client).unwrap();
    let task = |id: &str, state: &str, assignee: Value| {
        json!({"id": id, "kind": "task", "stage": "build", "title": id, "state": state,
            "assignee": assignee})
    };
    let main = |client: Client, session: &str| json!({"host": client.host(), "session": session});
    let child = json!({"host": client.host(), "session": "s2", "agent": "w1", "agentType": "w"});
    let batch = json!([
        {"id": "build", "kind": "stage", "title": "Build", "status": "active"},
        task("own", "active", main(client, "s2")),
        task("finished", "done", main(client, "s2")),
        task("reassigned", "active", main(client, "s3")),
        task("child", "active", child),
        task("other", "active", main(other, "s2")),
    ]);
    let written = yard.write("s2", &batch.to_string(), &["--host", client.host()]);
    assert_eq!(written["outcome"], "written", "{written}");
    reply(&yard, &client.start(&yard, "s2"));
    reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
    yard
}

/// The two hooks of session `s2` that end `client`'s work.
fn work_ends(client: Client, yard: &Yard) -> [Value; 2] {
    let end = client.session_end(yard, "s2");
    [end, client.interrupted(yard, "s2", "turn-one")]
}

/// The state of each task of [`assigned`], its own first.
fn states(yard: &Yard) -> [String; 5] {
    let read = yard.read("reader", &[]);
    ["own", "finished", "reassigned", "child", "other"].map(|id| {
        let body = &block(&read, id)["version"]["body"];
        assert!(body["assignee"].is_object(), "{id}: {body}");
        body["state"].as_str().unwrap().to_owned()
    })
}

const LEFT: [&str; 5] = ["active", "done", "active", "active", "active"];
const RELEASED: [&str; 5] = ["open", "done", "active", "active", "active"];

#[test]
fn a_session_s_end_and_an_interrupted_turn_return_the_agent_s_active_task_to_open() {
    for client in BOTH {
        type Ends = fn(Client, &Yard) -> Value;
        let ends: [Ends; 2] = [
            |client, yard| client.session_end(yard, "s2"),
            |client, yard| client.interrupted(yard, "s2", "turn-one"),
        ];
        for end in ends {
            let yard = assigned(client);
            let end = end(client, &yard);
            assert_eq!(states(&yard), LEFT);
            assert_eq!(reply(&yard, &end), json!({}));
            assert_eq!(states(&yard), RELEASED, "{end}");
            let read = yard.read("reader", &[]);
            let assignee = &block(&read, "own")["version"]["body"]["assignee"];
            assert_eq!(assignee, &json!({"host": client.host(), "session": "s2"}));
            let act = &block(&read, "own")["version"]["act"]["by"];
            assert_eq!(act, &json!({"host": client.host(), "session": "s2"}));
            // Told again, it writes nothing more.
            let revision = read["revision"].clone();
            reply(&yard, &end);
            assert_eq!(yard.read("reader", &[])["revision"], revision, "{end}");
        }
    }
}

#[test]
fn a_session_s_end_returns_its_task_though_its_own_state_cannot_be_saved() {
    for client in BOTH {
        let yard = assigned(client);
        let lock = super::state_path(&yard, client.host(), "s2").with_extension("lock");
        std::fs::remove_file(&lock).unwrap();
        std::fs::create_dir(&lock).unwrap();
        reply(&yard, &client.session_end(&yard, "s2"));
        assert_eq!(states(&yard), RELEASED, "{client:?}");
    }
}

#[test]
fn the_last_events_reach_the_page_though_the_release_waits_for_another_write_of_yard_log() {
    std::thread::scope(|scope| {
        for client in BOTH {
            for at in 0..2 {
                scope.spawn(move || ends_during_a_write(client, at));
            }
        }
    });
}

/// Ends `client`'s work by the hook `at` of [`work_ends`] while another write holds Yard Log for
/// longer than a hook has to keep and post its events.
fn ends_during_a_write(client: Client, at: usize) {
    let yard = assigned(client);
    std::fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
    let _served = Served::start(&yard, &[]);
    let end = &work_ends(client, &yard)[at];
    let path = yard.scratch.home().join("end.json");
    std::fs::write(&path, end.to_string()).unwrap();
    let locks = yard.scratch.0.join(".git/yard");
    let lock = locks.join(format!("{}.lock", BRANCH.replace('/', "%2F")));
    assert!(lock.exists(), "{:?}", snapshot(&locks).keys());
    let held = loft_ports::lock::lock(&lock).unwrap();
    let input = path.to_str().unwrap();
    let mut running = yard.spawn(&["hook", "--provider", "grok-build", "--input", input]);
    std::thread::sleep(Duration::from_millis(2500));
    let waits = running.try_wait().unwrap().is_none();
    drop(held);
    assert!(running.wait().unwrap().success());
    assert!(waits, "the release waits for the write before it");
    // The page server reads Yard Log to take the events, so it has them once the write ends, with
    // no other hook to send them.
    let began = Instant::now();
    while log(&yard, client).len() < 2 && began.elapsed() < Duration::from_secs(4) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        told(&log(&yard, client)),
        ["turn.start", "turn.end"],
        "{end}"
    );
    assert_eq!(states(&yard), RELEASED, "{end}");
}

#[test]
fn an_end_whose_events_the_page_server_never_takes_returns_the_task_all_the_same() {
    for client in BOTH {
        let yard = assigned(client);
        // It takes the connection and says nothing.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        name_server(&yard, silent.local_addr().unwrap().port());
        let home = yard.scratch.home().join(".yard");
        let mut server = yard.home_file("server.json");
        server["instance"] = json!("an-instance");
        std::fs::write(home.join("server.json"), server.to_string()).unwrap();
        std::fs::write(home.join("token"), "a-token").unwrap();
        let _held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
        let began = Instant::now();
        reply(&yard, &client.session_end(&yard, "s2"));
        assert!(began.elapsed() < Duration::from_secs(4), "{client:?}");
        assert_eq!(states(&yard), RELEASED, "{client:?}");
        let waiting = ["turn.start turn-one", "turn.end turn-one"];
        assert_eq!(turns(&yard, client), waiting, "{client:?}");
    }
}

#[test]
fn no_other_end_of_a_turn_and_no_end_of_another_agent_s_returns_a_task() {
    for client in BOTH {
        let yard = assigned(client);
        let ordinary = client.stop(&yard, "s2", "turn-one");
        let status = |status: &str| merged(ordinary.clone(), &json!({ "status": status }));
        let named = |name: &str, alias: &str| {
            let event = json!({"hookEventName": name, "hook_event_name": alias});
            merged(ordinary.clone(), &event)
        };
        let interrupted = client.interrupted(&yard, "s2", "turn-one");
        let end = client.session_end(&yard, "s2");
        let mut hooks = match client {
            // The client gives a status it does not know as an error, and never these words.
            Client::Window => vec![
                status("completed"),
                status("error"),
                status("Aborted"),
                status("canceled"),
                merged(ordinary.clone(), &json!({"status": ["aborted"]})),
            ],
            Client::Terminal => vec![
                named("stop_failure", "StopFailure"),
                status("aborted"),
                merged(ordinary.clone(), &json!({"reason": "canceled"})),
            ],
        };
        for hook in [&interrupted, &end] {
            for (field, value) in [("subagent_id", "w1"), ("agent_id", "w1")] {
                hooks.push(merged(hook.clone(), &json!({ field: value })));
            }
        }
        for hook in &hooks {
            // Each ends a turn that runs.
            reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
            reply(&yard, hook);
            assert_eq!(states(&yard), LEFT, "{hook}");
        }
        // An interruption of a turn that is over, late or told twice, says nothing of the next.
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
        reply(&yard, &interrupted);
        assert_eq!(states(&yard), LEFT, "{client:?}: a turn that is over");
        let unnamed = super::with(interrupted, &[(client.turn(), None)]);
        reply(&yard, &unnamed);
        assert_eq!(states(&yard), LEFT, "{client:?}: a turn no one names");
        let prompt = client.prompt(&yard, "s2", "turn-three");
        reply(&yard, &super::with(prompt, &[(client.turn(), None)]));
        reply(&yard, &unnamed);
        assert_eq!(states(&yard), LEFT, "{client:?}: two turns no one names");
    }
}

#[test]
fn an_interruption_that_names_no_turn_leaves_the_named_one_to_its_own_end() {
    for client in BOTH {
        let unnamed = |hook: Value| super::with(hook, &[(client.turn(), None)]);
        let read = Tool::Reads("src/lib.rs");
        for blank in [false, true] {
            let yard = assigned(client);
            let late = client.interrupted(&yard, "s2", " ");
            let late = if blank { late } else { unnamed(late) };
            let two = client.interrupted(&yard, "s2", "turn-two");
            // The window names the turn in each hook of a tool, the Terminal UI in none.
            let turn = json!({ "generation_id": "turn-two" });
            reply(&yard, &client.prompt(&yard, "s2", "turn-two"));
            reply(
                &yard,
                &merged(client.begins(&yard, "s2", "one", read), &turn),
            );
            reply(&yard, &late);
            assert_eq!(states(&yard), LEFT, "{client:?}");
            let ended = client.ends(&yard, "s2", "one", read, false);
            reply(&yard, &merged(ended, &turn));
            reply(&yard, &two);
            assert_eq!(states(&yard), RELEASED, "{client:?}");
            let turns = turns(&yard, client);
            let whole = [
                "turn.start turn-one",
                "turn.end turn-one",
                "turn.start turn-two",
                "tool.start turn-two",
                "tool.end turn-two",
                "turn.end turn-two",
            ];
            assert_eq!(turns, whole, "{client:?}");
        }
        // One of a turn that no one named ends it, and a stop ends the turn under way either way.
        let yard = open();
        reply(&yard, &client.start(&yard, "s2"));
        let prompt = client.prompt(&yard, "s2", "turn-one");
        reply(&yard, &unnamed(prompt.clone()));
        reply(&yard, &unnamed(client.interrupted(&yard, "s2", "")));
        assert_eq!(turns(&yard, client), ["turn.start -", "turn.end -"]);
        reply(&yard, &prompt);
        reply(&yard, &unnamed(client.stop(&yard, "s2", "")));
        let whole = [
            "turn.start -",
            "turn.end -",
            "turn.start turn-one",
            "turn.end turn-one",
        ];
        assert_eq!(turns(&yard, client), whole, "{client:?}");
    }
}

#[test]
fn an_end_leaves_a_merged_yard_log_one_that_is_absent_and_the_trees_served_as_they_were() {
    for client in BOTH {
        let mut merged = assigned(client);
        let root = format!(".yard/{BRANCH}/yardlog.yaml");
        merged.git = merged.git.holding("develop", &root, "a1");
        let absent = Yard::with_spec();
        stopped(&absent);
        reply(&absent, &client.start(&absent, "s2"));
        for yard in [merged, absent] {
            // A page server that runs and serves another tree alone.
            name_server(&yard, 7500);
            let home = yard.scratch.home().join(".yard");
            let _held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
            let trees = json!({ "trees": [home] }).to_string();
            std::fs::write(home.join("trees.json"), &trees).unwrap();
            let before = snapshot(&yard.scratch.0);
            reply(&yard, &client.session_end(&yard, "s2"));
            let after = snapshot(&yard.scratch.0);
            assert!(after == before, "{client:?}: a file changed");
            let served = std::fs::read_to_string(home.join("trees.json")).unwrap();
            assert_eq!(served, trees, "{client:?}: a tree is served again");
        }
    }
}
