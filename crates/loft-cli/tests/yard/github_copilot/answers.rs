//! What Yard Log holds of either client's agent: a question and a plan it sends, settled on the Yard
//! page and collected by a wait it repeats, whose heartbeat keeps the submission its own.

use serde_json::{Value, json};
use software_plant::Clock;

use super::native::CLIENTS;
use super::{HOST, SHELL_SESSION, context, open, root};
use crate::common::served::Served;
use crate::common::yard::{ASK, BRANCH, Yard, block, document};
use crate::common::{EPOCH, stderr};
use crate::yard::grok_build::answers::SENT;

/// `loft yard wait --heartbeat` on `submission` in the shell of `session`'s agent for at most
/// `timeout` seconds, and whether it exited 0.
fn wait(yard: &Yard, session: &str, submission: &str, timeout: &str) -> (bool, Value) {
    let args = [
        "wait",
        "--host",
        HOST,
        "--session",
        session,
        "--submission",
        submission,
        "--timeout",
        timeout,
        "--heartbeat",
    ];
    let output = yard.run_under(&args, &[(SHELL_SESSION, session)]);
    (output.status.success(), document("wait", &output))
}

#[test]
fn a_question_and_a_plan_of_either_client_are_settled_on_the_page_and_collected_by_a_repeated_wait()
{
    for client in CLIENTS {
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
        let served = Served::start(&yard, &["--tree", &root(&yard)]);
        context(&yard, &client.start(&yard, "s2"));
        for (id, batch, answer) in SENT {
            let write = ["write", "--host", HOST, "--session", "s2", "--send"];
            let sent = yard.run_with_under(&write, batch, &[(SHELL_SESSION, "s2")]);
            assert!(sent.status.success(), "{}", stderr(&sent));
            let sent = document("write", &sent);
            let submission = sent["submission"].as_str().unwrap();
            for _ in 0..2 {
                let (_, pending) = wait(&yard, "s2", submission, "0");
                assert_eq!(pending["outcome"], "pending", "{client:?} {id}");
            }
            let answer: Value = serde_json::from_str(answer).unwrap();
            let page = json!({"tree": root(&yard), "branch": BRANCH, "answers": [answer]});
            assert_eq!(served.post_as_page("/api/answer", &page).status, 200);
            let (_, settled) = wait(&yard, "s2", submission, "0");
            assert_eq!(settled["outcome"], "answered", "{client:?} {id}");
            assert_eq!(settled["takenUp"], false);
            assert_eq!(settled["blocks"][0]["id"], id);
        }
        let read = yard.read("s2", &["--host", HOST]);
        assert_eq!(block(&read, "q2")["answer"]["labels"], json!(["Blue"]));
        assert_eq!(block(&read, "q2")["answer"]["channel"], "page");
        assert_eq!(block(&read, "how")["outcome"]["verdict"], "approved");
    }
}

#[test]
fn a_wait_that_beats_keeps_the_submission_its_caller_s_own_until_60_seconds_after_it_was_heard() {
    for client in CLIENTS {
        let mut yard = open();
        context(&yard, &client.start(&yard, "s2"));
        context(&yard, &client.start(&yard, "s3"));
        let sent = yard.write("s2", SENT[0].1, &["--host", HOST, "--send"]);
        let submission = sent["submission"].as_str().unwrap().to_owned();
        let refused = |yard: &Yard| {
            let (taken, answer) = wait(yard, "s3", &submission, "0");
            assert!(!taken, "{client:?}: {answer}");
            assert_eq!(answer["errors"][0]["kind"], "heard", "{client:?}");
        };
        yard.clock = Clock::fixed(EPOCH + 59);
        refused(&yard);
        // A wait far longer than the 60 seconds ends with the session just heard, and is repeated.
        for begins in [59, 59 + 540] {
            yard.clock = Clock::fixed(EPOCH + begins).passing();
            let (_, pending) = wait(&yard, "s2", &submission, "540");
            assert_eq!(pending["outcome"], "pending", "{client:?}");
            yard.clock = Clock::fixed(EPOCH + begins + 540 + 59);
            refused(&yard);
        }
        yard.clock = Clock::fixed(EPOCH + 59 + 1080 + 60);
        let (taken, answer) = wait(&yard, "s3", &submission, "0");
        assert!(taken, "{client:?}: {answer}");
        assert_eq!(answer["takenUp"], true, "{client:?}: {answer}");
    }
}
