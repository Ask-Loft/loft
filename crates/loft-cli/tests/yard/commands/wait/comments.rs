//! A wait that the person's comment on a block of its submission returns: with the comment, the
//! block it names, the person and the time, once to the agent that waits, leaving the submission
//! open to be waited on again.

use std::time::{Duration, Instant};

use crate::common::served::served;
use crate::common::yard::{Yard, document, send, until_leased, wait};
use crate::yard::serve::logs::comments::comment;

#[test]
fn a_wait_returns_within_two_seconds_of_a_comment_with_it_and_leaves_the_submission_open() {
    let yard = Yard::new();
    let submission = send(&yard, "s1");
    let served = served(&yard);
    let waiting = yard.spawn(&["wait", "--session", "s1", "--submission", &submission]);
    until_leased(&yard, &submission);
    let made = served.post_as_page("/api/comment", &comment(&yard, "q1", "Why not both?"));
    assert_eq!(made.status, 200, "{}", made.json());
    let commented = Instant::now();
    let output = waiting.wait_with_output().unwrap();
    assert!(commented.elapsed() < Duration::from_secs(2));
    let waited = document("wait", &output);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(waited["outcome"], "commented", "{waited}");
    let [returned] = &waited["comments"].as_array().unwrap()[..] else {
        panic!("{waited}");
    };
    assert_eq!(returned["text"], "Why not both?");
    assert_eq!(returned["id"], "q1");
    assert_eq!(returned["block"], waited["blocks"][0]["key"]);
    assert_eq!(returned["act"]["by"]["name"], "Ada Reader");
    assert!(returned["act"]["at"].is_string(), "{returned}");
    let read = yard.read("s1", &[]);
    assert_eq!(
        read["submissions"][0]["open"][0]["key"],
        submission.as_str()
    );
    let (_, again) = wait(&yard, "s1", &submission, &["--timeout", "0"]);
    assert_eq!(again["outcome"], "pending", "{again}");
}

#[test]
fn a_comment_made_while_no_agent_waits_returns_once_at_the_next_wait() {
    let yard = Yard::new();
    let submission = send(&yard, "s1");
    let served = served(&yard);
    let made = served.post_as_page("/api/comment", &comment(&yard, "q1", "First."));
    assert_eq!(made.status, 200, "{}", made.json());
    let (code, first) = wait(&yard, "s1", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(0));
    assert_eq!(first["outcome"], "commented", "{first}");
    assert_eq!(first["comments"][0]["text"], "First.");
    let (_, again) = wait(&yard, "s1", &submission, &["--timeout", "0"]);
    assert_eq!(again["outcome"], "pending", "{again}");
    served.post_as_page("/api/comment", &comment(&yard, "q1", "Second."));
    let (_, later) = wait(&yard, "s1", &submission, &["--timeout", "0"]);
    let texts: Vec<&str> = (later["comments"].as_array().unwrap().iter())
        .map(|returned| returned["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["Second."], "{later}");
}

#[test]
fn a_wait_that_returns_a_comment_forgets_those_returned_on_submissions_of_its_yard_log_that_ended()
{
    let yard = Yard::new();
    let first = send(&yard, "s1");
    let served = served(&yard);
    served.post_as_page("/api/comment", &comment(&yard, "q1", "First."));
    let (_, waited) = wait(&yard, "s1", &first, &["--timeout", "0"]);
    assert_eq!(waited["outcome"], "commented", "{waited}");
    assert!(yard.home_file("comments.json").get(&first).is_some());
    yard.run(&["withdraw", "--session", "s1", "--submission", &first]);
    let again = send(&yard, "s1");
    served.post_as_page("/api/comment", &comment(&yard, "q1", "Second."));
    let (_, waited) = wait(&yard, "s1", &again, &["--timeout", "0"]);
    assert_eq!(waited["outcome"], "commented", "{waited}");
    let kept = yard.home_file("comments.json");
    assert!(kept.get(&first).is_none(), "{kept}");
    assert!(kept.get(&again).is_some(), "{kept}");
}

#[test]
fn a_wait_whose_machine_cannot_keep_what_it_returned_answers_as_though_no_comment_came() {
    let yard = Yard::new();
    let submission = send(&yard, "s1");
    let served = served(&yard);
    served.post_as_page("/api/comment", &comment(&yard, "q1", "Why?"));
    let kept = yard.scratch.home().join(".yard").join("comments.json");
    std::fs::create_dir_all(&kept).unwrap();
    let (code, waited) = wait(&yard, "s1", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(0), "{waited}");
    assert_eq!(waited["outcome"], "pending", "{waited}");
}

#[test]
fn a_wait_on_a_block_sent_again_returns_no_comment_made_before_it_was_sent_again() {
    let yard = Yard::new();
    let first = send(&yard, "s1");
    let served = served(&yard);
    let made = served.post_as_page("/api/comment", &comment(&yard, "q1", "Say why."));
    assert_eq!(made.status, 200, "{}", made.json());
    yard.run(&["withdraw", "--session", "s1", "--submission", &first]);
    let again = send(&yard, "s1");
    assert_ne!(again, first);
    let (_, waited) = wait(&yard, "s1", &again, &["--timeout", "0"]);
    assert_eq!(waited["outcome"], "pending", "{waited}");
}
