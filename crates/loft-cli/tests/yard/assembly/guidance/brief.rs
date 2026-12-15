//! What a station's brief reminds its agent of: to draw what it sends the person, at Build to name
//! the criteria each task builds, at QA to write the project's delivery steps as Ship's tasks; and
//! at Ship the steps left to take.

use serde_json::json;

use super::super::station_briefs::{CHECK, at_qa, building, check, text_at};
use super::super::{approve, gated, moving, started};
use crate::common::yard::Yard;

/// What every brief says of drawing.
const DRAW: &str = "Draw the states, the flows and the structure of what you send the person";

#[test]
fn every_brief_says_to_draw_what_the_station_sends_the_person_with_few_words_beside_it() {
    for (yard, station) in [(started(), "order"), (building(), "build"), (at_qa(), "qa")] {
        let text = text_at(&yard, station);
        assert!(text.contains(DRAW), "{text}");
        assert!(
            text.contains("keep the words to what the diagrams do not show"),
            "{text}"
        );
    }
}

#[test]
fn at_build_the_brief_says_that_each_task_names_the_criteria_it_builds() {
    let said = "Name in each task's `serves` the criteria it builds";
    assert!(text_at(&building(), "build").contains(said));
    assert!(!text_at(&started(), "order").contains(said));
}

/// The delivery step `id` as a task of Ship in the state `state`.
fn step(id: &str, title: &str, state: &str) -> serde_json::Value {
    json!({"id": id, "kind": "task", "stage": "ship", "title": title, "state": state})
}

/// An Assembly at Ship whose ship request the person approved together with two delivery steps
/// and one the agent dropped.
fn at_ship() -> Yard {
    let yard = at_qa();
    let declared = json!([{"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                           "checks": [CHECK]}]);
    yard.write("s1", &declared.to_string(), &[]);
    check(&yard, "0");
    let steps = json!([
        step(
            "describe",
            "Describe it with the pull request template",
            "open"
        ),
        step("wait", "Wait for the pull request's checks", "open"),
        step("announce", "Announce it in the channel", "dropped"),
    ]);
    let written = yard.write("s1", &steps.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let request = gated("ship-request", "ship", "ship-approved");
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "ship-request");
    let moved = yard.write("s1", &moving("qa", "ship"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

#[test]
fn at_qa_the_brief_says_to_write_the_project_s_delivery_steps_as_open_tasks_of_ship() {
    let text = text_at(&at_qa(), "qa");
    assert!(
        text.contains("find how the project delivers a change"),
        "{text}"
    );
    assert!(
        text.contains("write each step of it as an open task of the `ship` stage"),
        "{text}"
    );
}

#[test]
fn at_ship_the_brief_lists_each_delivery_step_neither_done_nor_dropped_with_its_state() {
    let yard = at_ship();
    let active = json!([step(
        "describe",
        "Describe it with the pull request template",
        "active"
    )]);
    let written = yard.write("s1", &active.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let text = text_at(&yard, "ship");
    assert!(
        text.contains("- Describe it with the pull request template: active\n- Wait for the pull request's checks: open"),
        "{text}"
    );
    assert!(!text.contains("Announce it in the channel"), "{text}");
}
