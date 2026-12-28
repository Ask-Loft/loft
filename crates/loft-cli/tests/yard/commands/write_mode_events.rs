//! The events of its writer's mode that `loft yard write` posts to a running page server: a
//! `plan.sent` for a plan it sends, and a `stage.active` for a stage it makes `active`; a stage a
//! passed gate makes `active` posts none.

use serde_json::Value;

use crate::common::served::Served;
use crate::common::yard::Yard;
use crate::common::yard::events::log;
use crate::yard::assembly::{approve, gated, started};

const STAGE: &str = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "planned"}]"#;

const PLAN: &str = r#"[{"id": "the-plan", "kind": "plan", "stage": "build", "title": "Plan", "markdown": "Steps."}]"#;

const ACTIVE: &str = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;

/// A Yard Log opened with a planned stage, its page server serving it.
fn served() -> (Yard, Served) {
    let yard = Yard::new();
    yard.write("s1", STAGE, &[]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// The kinds of session `s1`'s events that move an agent's mode, with the subagent each names.
fn moves(yard: &Yard) -> Vec<(String, Option<String>)> {
    log(yard, "s1")
        .iter()
        .filter(|event| matches!(event["kind"].as_str(), Some("plan.sent" | "stage.active")))
        .map(|event| {
            (
                event["kind"].as_str().unwrap().to_owned(),
                event["agent"]["id"].as_str().map(ToOwned::to_owned),
            )
        })
        .collect()
}

#[test]
fn a_plan_sent_is_posted_as_its_writer_s_event() {
    let (yard, _served) = served();
    yard.write("s1", PLAN, &["--send"]);
    assert_eq!(moves(&yard), [("plan.sent".to_owned(), None)]);
}

#[test]
fn a_plan_written_without_being_sent_posts_nothing() {
    let (yard, _served) = served();
    yard.write("s1", PLAN, &[]);
    assert_eq!(moves(&yard), []);
}

#[test]
fn a_subagent_s_plan_sent_names_the_subagent() {
    let (yard, _served) = served();
    yard.write(
        "s1",
        PLAN,
        &["--send", "--agent", "a-1", "--agent-type", "reviewer"],
    );
    let events: Vec<Value> = log(&yard, "s1")
        .into_iter()
        .filter(|event| event["kind"] == "plan.sent")
        .collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["agent"]["id"], "a-1");
    assert_eq!(events[0]["agent"]["type"], "reviewer");
}

#[test]
fn a_stage_made_active_is_posted_once_and_not_when_written_again_active() {
    let (yard, _served) = served();
    yard.write("s1", ACTIVE, &[]);
    yard.write("s1", ACTIVE, &[]);
    assert_eq!(moves(&yard), [("stage.active".to_owned(), None)]);
}

#[test]
fn a_stage_a_passed_gate_makes_active_is_read_active_and_posts_no_event() {
    let yard = started();
    let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    approve(&yard, "intent");
    let read = yard.read("s1", &[]);
    let status = |id: &str| {
        let stages = read["stages"].as_array().unwrap();
        let stage = stages.iter().find(|stage| stage["id"] == id).unwrap();
        stage["version"]["body"]["status"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        (status("order"), status("specify")),
        ("done".to_owned(), "active".to_owned())
    );
    assert_eq!(moves(&yard), []);
}

#[test]
fn a_stage_written_planned_done_or_dropped_posts_nothing() {
    let (yard, _served) = served();
    for status in ["planned", "done", "dropped"] {
        let batch = STAGE.replace("planned", status);
        yard.write("s1", &batch, &[]);
    }
    assert_eq!(moves(&yard), []);
}
