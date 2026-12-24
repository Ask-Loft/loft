//! A session's totals file names its totals format: every file is written in `yardtokens/3`, and
//! a file that names no format, such as one that carries only an earlier build's marker, reads as
//! `yardtokens/1`. A file of `yardtokens/2` reads as before and is written again in
//! `yardtokens/3`. The counts of totals map in every scope they hold, such as an upgrade making
//! each zero cache-write count unavailable. What a session spent before a Yard Log kept its first
//! event is written apart, under `before`, and the requests not counted by their number.

use serde_json::json;
use yardlog::session::others::Others;
use yardlog::session::totals::before::Before;
use yardlog::session::totals::{Request, Totals, TotalsFormat, Toward, Who};
use yardlog::session::usage::Counts;
use yardlog::{Agent, Delegate};

#[test]
fn every_totals_file_is_written_naming_the_current_totals_format() {
    let text = Totals::new("s1").text();
    assert!(text.starts_with("format: yardtokens/3\n"), "{text}");
    assert!(!text.contains("cacheWriteClassified"), "{text}");
    assert_eq!(TotalsFormat::CURRENT.to_string(), "yardtokens/3");
}

#[test]
fn a_totals_file_that_names_no_format_reads_as_the_first_totals_format() {
    let first = Some(TotalsFormat::new(1));
    assert_eq!(TotalsFormat::of(&json!({ "session": "s1" })), first);
    let marked = json!({ "session": "s1", "cacheWriteClassified": true });
    assert_eq!(TotalsFormat::of(&marked), first);
    let current = json!({ "format": "yardtokens/3" });
    assert_eq!(TotalsFormat::of(&current), Some(TotalsFormat::CURRENT));
    let older = TotalsFormat::of(&json!({ "format": "yardtokens/2" })).unwrap();
    assert!(older.is_known());
    let newer = TotalsFormat::of(&json!({ "format": "yardtokens/4" })).unwrap();
    assert!(!newer.is_known());
    assert_eq!(TotalsFormat::of(&json!({ "format": "yardlog/1" })), None);
}

#[test]
fn a_totals_file_of_the_second_format_reads_as_before_and_is_written_in_the_third_keeping_every_count()
 {
    let file = json!({
        "format": "yardtokens/2", "session": "s1", "host": "claude-code",
        "firstEnded": "2026-01-01T10:00:01Z", "lastEnded": "2026-01-01T10:00:02Z",
        "tokens": {"input":7,"cacheRead":3,"cacheWrite":2,"output":1},
        "stages": [{"stage":"shape","input":7,"cacheRead":3,"cacheWrite":2,"output":1,
            "agents":[{"agent":"main","input":7,"cacheRead":3,"cacheWrite":2,"output":1}]}],
        "agents": [{"agent":"main","model":"opus","input":7,"cacheRead":3,"cacheWrite":2,"output":1}],
        "submissions": [{"submission":"sub","input":7,"cacheRead":3,"cacheWrite":2,"output":1}],
    });
    let text = Totals::read(&file).text();
    let expected = "format: yardtokens/3
session: s1
host: claude-code
firstEnded: 2026-01-01T10:00:01Z
lastEnded: 2026-01-01T10:00:02Z
tokens:
  input: 7
  cacheRead: 3
  cacheWrite: 2
  output: 1
stages:
  - stage: shape
    input: 7
    cacheRead: 3
    cacheWrite: 2
    output: 1
    agents:
      - agent: main
        input: 7
        cacheRead: 3
        cacheWrite: 2
        output: 1
agents:
  - agent: main
    model: opus
    input: 7
    cacheRead: 3
    cacheWrite: 2
    output: 1
submissions:
  - submission: sub
    input: 7
    cacheRead: 3
    cacheWrite: 2
    output: 1
";
    assert_eq!(text, expected);
    for absent in [
        "hostVersion",
        "provider",
        "others",
        "cycles",
        "tasks",
        "noTask",
        "rounds",
    ] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
}

#[test]
fn mapping_the_counts_of_totals_reaches_every_scope_they_hold() {
    let zero = json!({"input":70,"cacheRead":30,"cacheWrite":0,"output":5});
    let keyed = |name: &str, key: &str| {
        let mut entry = zero.clone();
        entry[name] = json!(key);
        json!([entry])
    };
    let mut round = zero.clone();
    round["gate"] = json!("plan-approved");
    round["round"] = json!(1);
    let file = json!({
        "format": "yardtokens/3", "session": "s1", "host": "codex",
        "tokens": {"input":140,"cacheRead":60,"cacheWrite":4,"output":10},
        "stages": [{"stage":"shape","input":70,"cacheRead":30,"cacheWrite":0,"output":5,
            "agents":[{"agent":"main","input":70,"cacheRead":30,"cacheWrite":0,"output":5}]}],
        "noStage": zero,
        "agents": [{"agent":"main","model":"fixture","input":70,"cacheRead":30,"cacheWrite":0,"output":5}],
        "submissions": [{"submission":"sub","input":70,"cacheRead":30,"cacheWrite":0,"output":5}],
        "cycles": keyed("cycle", "c1"),
        "tasks": keyed("task", "t1"),
        "noTask": zero,
        "rounds": [round],
    });
    let mut totals = Totals::read(&file);
    totals.map_counts(Counts::without_zero_write);
    let text = totals.text();
    assert!(!text.contains("cacheWrite: 0"), "{text}");
    assert!(text.contains("cacheWrite: 4"), "{text}");
    assert_eq!(text.matches("input: 70").count(), 9, "{text}");
}

/// A model request of `who` on `model` with the four counts `input`, 1, 1 and 1.
fn request<'a>(who: &'a Who, model: &'a str, input: u64) -> Request<'a> {
    Request {
        host: "claude-code",
        host_version: None,
        at: "2026-01-01T10:00:00Z".parse().unwrap(),
        who,
        model,
        provider: None,
        compaction: false,
        tokens: Some(Counts::read(
            &json!({"input": input, "cacheRead": 1, "cacheWrite": 1, "output": 1}),
        )),
        others: Others::default(),
    }
}

/// What a session spent before a Yard Log kept its first event: the main agent's request and a
/// subagent's, on their own models.
fn spent_before() -> Before {
    let sub = Who::Sub {
        id: "a1".to_owned(),
        kind: "Explore".to_owned(),
    };
    let mut before = Before::default();
    assert!(before.count(&request(&Who::Main, "opus", 50)));
    assert!(before.count(&request(&sub, "haiku", 20)));
    before
}

#[test]
fn requests_made_before_the_first_kept_event_are_written_apart_and_add_to_no_other_count() {
    let mut totals = Totals::new("s1");
    totals.set_apart(Some(&spent_before()), 0);
    let toward = Toward {
        stage: Some("build"),
        ..Toward::default()
    };
    totals.apply(&request(&Who::Main, "opus", 7), toward);
    let expected = "format: yardtokens/3
session: s1
host: claude-code
firstEnded: 2026-01-01T10:00:00Z
lastEnded: 2026-01-01T10:00:00Z
tokens:
  input: 7
  cacheRead: 1
  cacheWrite: 1
  output: 1
stages:
  - stage: build
    input: 7
    cacheRead: 1
    cacheWrite: 1
    output: 1
    agents:
      - agent: main
        input: 7
        cacheRead: 1
        cacheWrite: 1
        output: 1
agents:
  - agent: main
    model: opus
    input: 7
    cacheRead: 1
    cacheWrite: 1
    output: 1
before:
  - agent: main
    model: opus
    input: 50
    cacheRead: 1
    cacheWrite: 1
    output: 1
  - agent: a1
    type: Explore
    model: haiku
    input: 20
    cacheRead: 1
    cacheWrite: 1
    output: 1
";
    assert_eq!(totals.text(), expected);
}

#[test]
fn requests_not_counted_are_written_as_their_number_and_add_nothing_to_the_four_counts() {
    let mut totals = Totals::new("s1");
    totals.apply(&request(&Who::Main, "opus", 7), Toward::default());
    let counted = totals.text();
    totals.set_apart(None, 2);
    totals.set_apart(None, 1);
    let text = totals.text();
    assert_eq!(text, format!("{counted}notCounted: 3\n"));
    let none = Totals::new("s1").text();
    assert!(
        !none.contains("notCounted") && !none.contains("before"),
        "{none}"
    );
}

#[test]
fn a_totals_file_reads_back_its_counts_before_and_its_requests_not_counted() {
    let mut totals = Totals::new("s1");
    totals.set_apart(Some(&spent_before()), 0);
    totals.apply(&request(&Who::Main, "opus", 7), Toward::default());
    totals.set_apart(None, 4);
    let text = totals.text();
    let rows = |before: &Before| before.json();
    let file = json!({
        "format": "yardtokens/3", "session": "s1", "host": "claude-code",
        "firstEnded": "2026-01-01T10:00:00Z", "lastEnded": "2026-01-01T10:00:00Z",
        "tokens": {"input":7,"cacheRead":1,"cacheWrite":1,"output":1},
        "noStage": {"input":7,"cacheRead":1,"cacheWrite":1,"output":1},
        "agents": [{"agent":"main","model":"opus","input":7,"cacheRead":1,"cacheWrite":1,"output":1}],
        "before": rows(&spent_before()),
        "notCounted": 4,
    });
    assert_eq!(Totals::read(&file).text(), text);
}

#[test]
fn counts_before_read_from_an_event_log_line_are_the_counts_written() {
    let before = spent_before();
    assert_eq!(Before::read(&before.json()), before);
    assert!(Before::default().is_empty());
    assert!(!before.is_empty());
}

#[test]
fn a_compaction_that_reports_no_tokens_counts_nothing_before() {
    let mut before = Before::default();
    let mut compaction = request(&Who::Main, "opus", 1);
    compaction.compaction = true;
    compaction.tokens = None;
    assert!(!before.count(&compaction));
    assert!(before.is_empty());
}

#[test]
fn a_zero_cache_write_count_is_made_unavailable_and_every_other_count_kept() {
    let zero = Counts::read(&json!({"input":1,"cacheRead":0,"cacheWrite":0,"output":0}));
    let unavailable = Counts::read(&json!({"input":1,"cacheRead":0,"output":0}));
    assert_eq!(zero.without_zero_write(), unavailable);
    let positive = Counts::read(&json!({"input":1,"cacheRead":0,"cacheWrite":3,"output":0}));
    assert_eq!(positive.without_zero_write(), positive);
    assert_eq!(unavailable.without_zero_write(), unavailable);
}

#[test]
fn the_launch_of_a_t3_delegate_is_named_in_its_totals_file_and_read_back_from_it() {
    let delegate = Delegate {
        launcher: Some(Agent::main_in("codex", "s9")),
        role: Some("review".to_owned()),
    };
    let mut totals = Totals::new("s1");
    let toward = Toward {
        delegate: Some(&delegate),
        ..Toward::default()
    };
    totals.apply(&request(&Who::Main, "opus", 7), toward);
    totals.apply(&request(&Who::Main, "opus", 7), Toward::default());
    let text = totals.text();
    let named =
        "delegate:\n  launcher:\n    host: codex\n    session: \"s9\"\n  role: \"review\"\n";
    assert!(text.contains(named), "{text}");
    let file = json!({ "format": "yardtokens/3", "session": "s1", "delegate": delegate.json() });
    assert!(Totals::read(&file).text().contains(named));
    let plain = json!({ "format": "yardtokens/3", "session": "s1" });
    assert_eq!(Totals::read(&plain), Totals::new("s1"));
}
