//! A Copilot session in which Yard Client waits to be asked: what its start says, that a prompt whose
//! first line is `Use Yard` is served in that session alone, whichever of the two hooks comes first,
//! and the sessions that need not ask.

use std::fs;

use serde_json::{Value, json};

use super::{HOST, but, context, context_at, open, prompt, reply, start, with};
use crate::common::served::free_port;
use crate::common::yard::{ASK, BRANCH, EPOCH_TEXT, Yard, document, name_server, on_head};
use crate::yard::agents::on_request::{ASKING, NOT_ASKING, asked, on_request, waiting};
use crate::yard::assembly::started_with;
use crate::yard::grok_build::delivery::Started;
use crate::yard::grok_build::{kept, readers, stopped};

/// What a session's agent is told as it starts while Yard Client waits.
const WAITING: &str = "Yard Client waits in this repository until the person asks for it with a \
    prompt whose first line is exactly `Use Yard`. Until then, work as you would without it: keep \
    no Yard Log, and do not load the `yard` skill.";

fn assert_briefed(text: &str) {
    assert!(text.contains("Yard Log is open, at revision 1"), "{text}");
    assert!(
        text.contains("--host github-copilot --session=s2"),
        "{text}"
    );
    assert!(!text.contains("waits in this repository"), "{text}");
}

#[test]
fn a_waiting_start_says_only_how_the_person_asks_and_nothing_is_read_started_or_recorded() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let yard = on_request(yard);
    // One that is named would be heard, and would be started if it did not run.
    name_server(&yard, 7500);
    let before = kept(&yard);
    for source in ["new", "startup", "resume"] {
        let hook = but(&start(&yard, "s2"), "source", source);
        assert_eq!(context(&yard, &hook), WAITING);
    }
    assert_eq!(reply(&yard, &prompt(&yard, "s2", "Go on")), json!({}));
    assert_eq!(kept(&yard), before, "Yard's state changed");
}

#[test]
fn the_words_anywhere_but_as_the_whole_first_line_of_a_prompt_leave_the_session_waiting() {
    let yard = waiting(open());
    let before = kept(&yard);
    for words in NOT_ASKING {
        assert_eq!(
            reply(&yard, &prompt(&yard, "s2", words)),
            json!({}),
            "{words:?}"
        );
        // The prompt a start opens with asks for nothing until its own hook comes.
        let opened = but(&start(&yard, "s2"), "initial_prompt", words);
        assert_eq!(context(&yard, &opened), WAITING);
    }
    let opened = [
        ("initial_prompt", Some(json!("Use Yard"))),
        ("prompt", Some(json!("Use Yard"))),
    ];
    assert_eq!(context(&yard, &with(start(&yard, "s2"), &opened)), WAITING);
    assert_eq!(kept(&yard), before, "Yard's state changed");
}

#[test]
fn a_prompt_that_asks_is_briefed_for_its_session_alone_and_only_that_it_asked_is_kept() {
    for words in ["Use Yard", ASKING, "Use Yard\r\nSECRET plan"] {
        let yard = waiting(open());
        for session in ["s2", "s3"] {
            assert_eq!(context(&yard, &start(&yard, session)), WAITING);
        }
        assert_briefed(&context(&yard, &prompt(&yard, "s2", words)));
        assert_eq!(asked(&yard), json!({"github-copilot~s2": EPOCH_TEXT}));
        assert_eq!(readers(&yard), json!({"github-copilot~s2": 1}));
        // The other session still waits, and so does this id under another host.
        assert_eq!(context(&yard, &start(&yard, "s3")), WAITING);
        let other = yard.run(&["protocol", "--host", "codex", "--session", "s2"]);
        let other = document("protocol", &other);
        assert_eq!(other["workingTree"]["onRequest"], true, "{other}");
        for (path, held) in kept(&yard).into_iter().flatten() {
            let held = String::from_utf8_lossy(&held).into_owned();
            assert!(!held.contains("SECRET"), "{path}: {held}");
            assert!(!held.contains("Use Yard"), "{path}: {held}");
        }
    }
}

#[test]
fn a_session_is_served_whether_its_start_comes_before_the_prompt_that_asks_or_after_it_or_never() {
    // After a start that waited, and with none: the prompt itself is briefed.
    for started in [true, false] {
        let yard = waiting(open());
        if started {
            assert_eq!(context(&yard, &start(&yard, "s2")), WAITING);
        }
        assert_briefed(&context(&yard, &prompt(&yard, "s2", ASKING)));
        // A later start is briefed as any other, and a later prompt gives nothing again.
        assert_briefed(&context(&yard, &start(&yard, "s2")));
        for words in ["Go on", ASKING] {
            assert_eq!(reply(&yard, &prompt(&yard, "s2", words)), json!({}));
        }
    }
}

#[test]
fn a_prompt_that_asks_starts_the_page_server_and_the_start_that_waited_did_not() {
    let yard = Started(on_request(Yard::with_spec()));
    let yard = &yard.0;
    let port = free_port();
    context_at(yard, &start(yard, "s2"), port);
    assert!(!yard.scratch.home().join(".yard/server.json").exists());
    context_at(yard, &prompt(yard, "s2", ASKING), port);
    assert_eq!(yard.home_file("server.json")["port"], port);
}

#[test]
fn an_explicit_request_recovers_a_missing_start_in_a_served_session() {
    let yard = open();
    assert_briefed(&context(&yard, &prompt(&yard, "s2", ASKING)));
    assert_eq!(readers(&yard), json!({"github-copilot~s2": 1}));
}

#[test]
fn an_explicit_request_retries_an_unavailable_first_briefing_after_repair() {
    let yard = waiting(open());
    let file = yard.folder(BRANCH).join("yardlog.yaml");
    let saved = fs::read(&file).unwrap();
    fs::write(&file, "SECRET: [").unwrap();
    let request = prompt(&yard, "s2", ASKING);
    assert_eq!(
        reply(&yard, &request),
        json!({"additionalContext": "Yard is unavailable."})
    );
    fs::write(&file, saved).unwrap();
    assert_briefed(&context(&yard, &request));
    assert_eq!(readers(&yard), json!({"github-copilot~s2": 1}));
}

#[test]
fn a_request_is_briefed_until_its_own_session_has_read_the_branch_and_nothing_else_is() {
    let mut yard = open();
    // Another session's read, and this id's under another host, are not its own.
    context(&yard, &start(&yard, "s3"));
    yard.read("s2", &["--host", "codex", "--mark-read"]);
    let before = kept(&yard);
    // An ordinary prompt gives no briefing for a start that was never heard.
    assert_eq!(reply(&yard, &prompt(&yard, "s2", "Go on")), json!({}));
    assert_eq!(kept(&yard), before, "Yard's state changed");
    let asking = prompt(&yard, "s2", ASKING);
    assert_briefed(&context(&yard, &asking));
    let before = kept(&yard);
    assert_eq!(reply(&yard, &asking), json!({}));
    assert_eq!(kept(&yard), before, "Yard's state changed");
    // Another branch's Yard Log is another to read.
    yard.git = on_head("feat/other");
    yard.write("s1", ASK, &[]);
    let text = context(&yard, &asking);
    assert!(text.contains("Yard Log of `feat/other`"), "{text}");
    assert_eq!(reply(&yard, &asking), json!({}));
}

#[test]
fn a_request_where_the_branch_has_no_yard_log_is_briefed_each_time_since_no_read_is_marked() {
    for yard in [Yard::opted_in(), on_request(Yard::new())] {
        stopped(&yard);
        for _ in 0..2 {
            let text = context(&yard, &prompt(&yard, "s2", ASKING));
            assert!(text.contains("no Yard Log yet"), "{text}");
            assert!(text.contains("--host github-copilot --session=s2"));
        }
        assert_eq!(reply(&yard, &prompt(&yard, "s2", "Go on")), json!({}));
        assert!(!yard.scratch.home().join(".yard/last-read.json").exists());
        assert!(!yard.scratch.0.join(".yard").exists());
    }
}

#[test]
fn a_request_whose_briefing_cannot_be_had_is_told_that_yard_is_unavailable() {
    let notice = json!({"additionalContext": "Yard is unavailable."});
    let yard = waiting(open());
    fs::write(yard.folder(BRANCH).join("yardlog.yaml"), "SECRET: [").unwrap();
    assert_eq!(reply(&yard, &prompt(&yard, "s2", ASKING)), notice);
    // Nor is one that cannot be recorded passed over in silence: the session waits on.
    let yard = waiting(open());
    let asked = yard.scratch.home().join(".yard/asked.json");
    fs::create_dir(&asked).unwrap();
    assert_eq!(reply(&yard, &prompt(&yard, "s2", ASKING)), notice);
    fs::remove_dir(asked).unwrap();
    assert_eq!(context(&yard, &start(&yard, "s2")), WAITING);
}

#[test]
fn a_session_that_wrote_yard_log_or_works_beside_an_assembly_is_briefed_without_asking() {
    let yard = waiting(open());
    let note = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "x"}]"#;
    yard.write("s2", note, &["--host", HOST]);
    let text = context(&yard, &start(&yard, "s2"));
    assert!(text.contains("Yard Log is open, at revision 2"), "{text}");
    assert_eq!(context(&yard, &start(&yard, "s3")), WAITING);
    let yard = waiting(started_with(Yard::new()));
    let text = context(&yard, &start(&yard, "s2"));
    assert!(text.contains("Yard Log is open"), "{text}");
    assert_eq!(asked(&yard), Value::Null);
}
