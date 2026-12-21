//! A question and a plan each client's agent sends, settled on the Yard page and collected by
//! `loft yard wait --heartbeat`, whose pending result keeps the submission the agent's own.

use serde_json::{Value, json};
use software_plant::Clock;

use super::native::BOTH;
use super::{reply, root};
use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::yard::{ASK, BRANCH, Yard, block, document};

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
