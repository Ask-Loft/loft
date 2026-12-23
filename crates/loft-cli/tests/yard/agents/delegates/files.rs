//! The files of a T3 delegate's session name its launcher, and its activity file the stage each of
//! its turns worked for, the same once the page server is started again.

use serde_json::{Value, json};

use super::{Host, linked};
use crate::common::served::{Served, log_of};
use crate::common::yard::events::{
    consulting_descriptor, dir, event, merged, open, post, posted_log, session_file, tokens,
};
use crate::common::yard::{BRANCH, Yard, block};

const FOLDERS: [&str; 3] = ["tokens", "activity", "consultation"];

/// An event of `kind` of the session `child` at `second`, with `more`.
fn of_child(yard: &Yard, kind: &str, second: u32, more: &Value) -> Value {
    let named = merged(json!({"session": "child"}), more);
    event(yard, kind, second, &named)
}

fn begins(yard: &Yard, second: u32) -> Value {
    let described = json!({ "adapter": consulting_descriptor(true) });
    of_child(yard, "turn.start", second, &described)
}

/// What the session `child` does after its turn starts: a read of the specification, a request and
/// the turn's end.
fn works(yard: &Yard, second: u32) -> Vec<Value> {
    let call = json!({"tool": "Read", "call": "c1", "reads": ["spec"]});
    let spent = json!({"model": "opus", "tokens": tokens(7, 0, 0, 1)});
    vec![
        of_child(yard, "tool.start", second, &call),
        of_child(yard, "request", second + 1, &spent),
        of_child(yard, "turn.end", second + 2, &json!({})),
    ]
}

fn file(yard: &Yard, folder: &str) -> String {
    session_file(yard, folder, "child").unwrap_or_else(|| panic!("no {folder} file"))
}

fn links(yard: &Yard, launcher: &Value) {
    linked(yard, (Host::Claude, "child"), launcher, &dir(yard));
}

fn stage(yard: &Yard, id: &str) -> String {
    let read = yard.read("s1", &[]);
    block(&read, id)["key"].as_str().unwrap().to_owned()
}

#[test]
fn each_file_of_a_delegate_s_session_names_its_launcher_and_its_role_in_its_own_format() {
    let (yard, served) = open();
    let sub = json!({"host": "codex", "session": "s1", "agent": "a1", "agentType": "Plan"});
    links(&yard, &sub);
    post(&served, &[begins(&yard, 1)]);
    post(&served, &works(&yard, 2));
    let named = "delegate:\n  launcher:\n    host: codex\n    session: \"s1\"\n    agent: \"a1\"\n    \
                 agentType: \"Plan\"\n  role: \"review\"\n";
    for folder in FOLDERS {
        let text = file(&yard, folder);
        assert!(text.contains(named), "{folder}: {text}");
    }
    assert!(file(&yard, "tokens").starts_with("format: yardtokens/3\n"));
    assert!(file(&yard, "consultation").starts_with("format: yardconsult/2\n"));
}

#[test]
fn each_file_of_a_delegate_whose_launcher_is_not_known_says_so() {
    let (yard, served) = open();
    links(&yard, &json!("unknown"));
    post(&served, &[begins(&yard, 1)]);
    post(&served, &works(&yard, 2));
    for folder in FOLDERS {
        let text = file(&yard, folder);
        assert!(text.contains("delegate:\n  launcher: unknown\n"), "{text}");
    }
}

#[test]
fn the_files_of_a_session_with_no_link_say_nothing_of_a_launcher_whatever_its_events_say() {
    let (yard, served) = open();
    let claims = json!({"delegate": {"launcher": "unknown"}});
    post(&served, &[merged(begins(&yard, 1), &claims)]);
    post(&served, &works(&yard, 2));
    for folder in FOLDERS {
        let text = file(&yard, folder);
        assert!(!text.contains("delegate"), "{folder}: {text}");
    }
    assert!(!file(&yard, "activity").contains("    stage:"));
    assert_eq!(posted_log(&yard, "child")[0].get("delegate"), None);
}

#[test]
fn each_turn_of_a_delegate_is_kept_with_the_stage_it_worked_for_as_it_started() {
    let (yard, served) = open();
    links(&yard, &Host::Claude.main("s1"));
    let shape = stage(&yard, "shape");
    post(&served, &[begins(&yard, 1)]);
    let moved = r#"[{"id": "shape", "kind": "stage", "title": "S", "status": "done"},
        {"id": "next", "kind": "stage", "title": "N", "status": "active"}]"#;
    yard.write("s1", moved, &[]);
    post(&served, &works(&yard, 2));
    post(&served, &[begins(&yard, 10)]);
    let text = file(&yard, "activity");
    let next = stage(&yard, "next");
    let first = format!(
        "turns:\n  - started: 2026-01-01T10:00:01Z\n    ended: 2026-01-01T10:00:04Z\n    \
         stage: {shape}\n  - started: 2026-01-01T10:00:10Z\n    stage: {next}\n"
    );
    assert!(text.contains(&first), "{text}");
}

#[test]
fn a_first_turn_that_starts_before_the_link_is_known_is_kept_with_the_launcher_s_stage() {
    let (yard, served) = open();
    post(&served, &[begins(&yard, 1)]);
    assert!(!file(&yard, "activity").contains("stage:"));
    links(&yard, &Host::Claude.main("s1"));
    post(&served, &works(&yard, 2));
    let shape = stage(&yard, "shape");
    let turn = format!(
        "turns:\n  - started: 2026-01-01T10:00:01Z\n    ended: 2026-01-01T10:00:04Z\n    \
         stage: {shape}\n"
    );
    let text = file(&yard, "activity");
    assert!(text.contains(&turn), "{text}");
}

#[test]
fn a_page_server_started_again_writes_the_same_files_though_the_link_is_gone() {
    let (yard, served) = open();
    post(&served, &[begins(&yard, 1)]);
    links(&yard, &Host::Claude.main("s1"));
    post(&served, &works(&yard, 2));
    let texts = || FOLDERS.map(|folder| file(&yard, folder));
    let written = texts();
    drop(served);
    std::fs::remove_file(yard.scratch.home().join(".yard/delegates.json")).unwrap();
    let tree = yard.scratch.0.display().to_string();
    let again = Served::start(&yard, &["--tree", &tree]);
    // An event kept before is not kept twice, and the files are written as they are held.
    let more = of_child(&yard, "compaction", 9, &json!({}));
    post(&again, &[more]);
    let first = |text: &str| {
        text.lines()
            .take_while(|line| !line.starts_with("lastEnded"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    for (before, after) in written.iter().zip(&texts()) {
        assert_eq!(first(before), first(after));
    }
    assert!(texts()[1].contains("    stage: "), "{}", texts()[1]);
    assert!(texts().iter().all(|text| text.contains("session: \"s1\"")));
}

#[test]
fn a_file_whose_launcher_does_not_read_is_read_as_that_of_no_delegate() {
    let (yard, served) = open();
    links(&yard, &json!("unknown"));
    post(&served, &[begins(&yard, 1)]);
    let note = r#"[{"id": "n", "kind": "note", "stage": "shape", "markdown": "n"}]"#;
    yard.write("s1", note, &[]);
    drop(served);
    let folder = yard.scratch.0.join(".yard").join(BRANCH).join("activity");
    // Of a session that ran on another machine, so that the page server keeps none of its own.
    let text = std::fs::read_to_string(folder.join("child.yaml")).unwrap();
    let text = text.replace("session: child", "session: other");
    let broken = text.replace("launcher: unknown", "launcher:\n    host: codex");
    assert_ne!(text, broken);
    std::fs::write(folder.join("other.yaml"), broken).unwrap();
    let served = Served::start(&yard, &["--tree", &dir(&yard)]);
    let log = log_of(&yard, &served, BRANCH);
    let files = log["activity"].as_array().unwrap();
    let mut files = files.iter();
    let other = files.find(|file| file["session"] == "other").unwrap();
    assert_eq!(other.get("delegate"), None, "{other}");
}
