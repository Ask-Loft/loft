use serde_json::{Value, json};

use yardlog::session::placed::{Placed, Round};
use yardlog::session::totals::{Totals, Toward};

use super::count;
use crate::yard::session::event::Event;
use crate::yard::session::session_files::as_read;

fn request(second: u32, more: &Value) -> Event {
    let mut posted = json!({"host":"codex","session":"s1","dir":"/work",
        "at":format!("2026-01-01T10:00:{second:02}Z"),"kind":"request","model":"fixture"});
    for (name, value) in more.as_object().unwrap() {
        posted[name] = value.clone();
    }
    Event::read(&posted).unwrap()
}

/// Toward `stage`, with `open` the submissions open.
fn toward<'a>(stage: Option<&'a str>, open: &'a [String]) -> Toward<'a> {
    Toward {
        stage,
        open,
        placed: None,
        delegate: None,
    }
}

#[test]
fn a_totals_file_read_back_is_written_as_the_same_text() {
    let mut totals = Totals::new("s1");
    let measured = json!({"input":70,"cacheRead":30,"cacheWrite":0,"output":5});
    let partly = json!({"input":7,"cacheRead":3,"output":1});
    let sub = json!({"id":"r1","type":"review"});
    count(
        &mut totals,
        &request(1, &json!({"tokens":measured})),
        toward(Some("shape"), &[]),
    );
    let open = ["sub".to_owned()];
    let event = request(2, &json!({"tokens":partly,"agent":sub}));
    count(&mut totals, &event, toward(Some("shape"), &open));
    count(
        &mut totals,
        &request(3, &json!({"tokens":measured})),
        toward(None, &open),
    );
    count(&mut totals, &request(4, &json!({})), toward(None, &[]));
    let compaction = request(5, &json!({"kind":"compaction","tokens":measured}));
    count(&mut totals, &compaction, toward(Some("build"), &[]));
    let placed = Placed {
        cycle: "c1".to_owned(),
        task: Some("t1".to_owned()),
        round: Some(Round {
            gate: "plan-approved".to_owned(),
            number: 2,
        }),
    };
    let reported = request(
        6,
        &json!({"tokens":measured,"provider":"anthropic","hostVersion":"2.1.0",
            "others":{"cacheWrite5m":4,"webSearches":1},"tools":["Bash","Read","Bash"]}),
    );
    let at_build = Toward {
        placed: Some(&placed),
        ..toward(Some("build"), &[])
    };
    count(&mut totals, &reported, at_build);
    let unplaced = Placed {
        task: None,
        round: None,
        ..placed.clone()
    };
    let no_task = Toward {
        placed: Some(&unplaced),
        ..toward(Some("build"), &[])
    };
    count(
        &mut totals,
        &request(7, &json!({"tokens":measured})),
        no_task,
    );
    let text = totals.text();
    for field in [
        "partial:",
        "type: review",
        "noStage:",
        "submissions:",
        "format: yardtokens/3",
        "hostVersion: 2.1.0",
        "provider: anthropic",
        "cacheWrite5m: 4",
        "webSearches: 1",
        "tool: Bash\n",
        "calls: 2",
        "cycles:",
        "task: t1",
        "noTask:",
        "gate: plan-approved",
        "round: 2",
    ] {
        assert!(text.contains(field), "{field} in {text}");
    }
    let read = Totals::read(&as_read(&text));
    assert_eq!(read.text(), text);
}
