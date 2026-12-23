//! What the page reads of a T3 delegate: its session's launch, its turns with their stages, and its
//! tokens and its calls apart from any main agent's.

use serde_json::{Value, json};

use super::{Host, linked};
use crate::common::served::log_of;
use crate::common::yard::events::{consulting_descriptor, dir, event, merged, open, post, tokens};
use crate::common::yard::{BRANCH, Yard, document};

/// A turn of the Claude Code session `session` that reads the specification and spends `input`.
fn turn(yard: &Yard, session: &str, input: u64) -> Vec<Value> {
    let of = |kind: &str, second: u32, more: &Value| {
        event(
            yard,
            kind,
            second,
            &merged(json!({ "session": session }), more),
        )
    };
    let described = json!({ "adapter": consulting_descriptor(true) });
    let call = json!({"tool": "Read", "call": "c1", "reads": ["spec"]});
    let spent = json!({"model": "opus", "tokens": tokens(input, 0, 0, 1)});
    vec![
        of("turn.start", 1, &described),
        of("tool.start", 2, &call),
        of("request", 3, &spent),
        of("turn.end", 4, &json!({})),
    ]
}

fn of<'a>(rows: &'a Value, field: &str, value: &str) -> &'a Value {
    let mut rows = rows.as_array().unwrap().iter();
    let found = rows.find(|row| row[field] == value);
    found.unwrap_or_else(|| panic!("no row whose {field} is {value}"))
}

#[test]
fn the_page_reads_a_delegate_with_its_launch_and_never_within_a_main_agent_s_counts() {
    let (yard, served) = open();
    let child = (Host::Claude, "child");
    linked(&yard, child, &Host::Claude.main("s1"), &dir(&yard));
    post(&served, &turn(&yard, "s1", 10));
    post(&served, &turn(&yard, "child", 100));
    let log = log_of(&yard, &served, BRANCH);
    let launch = json!({"launcher": Host::Claude.main("s1"), "role": "review"});
    let activity = of(&log["activity"], "session", "child");
    let shape = &log["stages"][0]["key"];
    assert_eq!(activity["delegate"], launch);
    assert_eq!(&activity["turns"][0]["stage"], shape);
    let sums = &log["tokenSums"];
    let main = of(&sums["agentsApart"], "agent", "main");
    assert_eq!(main["tokens"]["input"], 10);
    let own = of(&sums["agentsApart"], "agent", "child");
    assert_eq!(
        (&own["type"], &own["delegate"]),
        (&json!("review"), &launch)
    );
    assert_eq!(own["tokens"]["input"], 100);
    assert_eq!(sums["stages"][0]["tokens"]["input"], 110);
    let within = of(&sums["stages"][0]["agents"], "agent", "child");
    assert_eq!(within["delegate"], launch);
    let consulted = &log["consultationSums"]["agents"];
    assert_eq!(of(consulted, "type", "main")["counts"]["specReads"], 1);
    assert_eq!(of(consulted, "type", "review")["counts"]["specReads"], 1);
    let report = document("consultation", &yard.run(&["consultation"]));
    assert_eq!(&report["agents"], consulted);
}

#[test]
fn a_question_a_delegate_asked_is_listed_with_its_launch_where_everything_that_waits_is() {
    let (yard, served) = open();
    let child = (Host::Claude, "child");
    linked(&yard, child, &Host::Claude.main("s1"), &dir(&yard));
    let asks = json!([{"id": "q9", "kind": "question", "stage": "shape", "prompt": "Which?",
        "header": "Which", "options": [{"label": "A", "detail": "a"}, {"label": "B", "detail": "b"}]}]);
    yard.write("child", &asks.to_string(), &["--send"]);
    let listing = served.get("/api/trees").json();
    let waits = listing["waiting"].as_array().unwrap();
    let launch = |session: &str| {
        let sent = waits
            .iter()
            .find(|wait| wait["agent"]["session"] == session);
        sent.unwrap_or_else(|| panic!("{listing}")).get("delegate")
    };
    let launched = json!({"launcher": Host::Claude.main("s1"), "role": "review"});
    assert_eq!(launch("child"), Some(&launched));
    assert_eq!(launch("s1"), None);
}
