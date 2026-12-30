//! What a station's brief reminds its agent of: to draw what it sends the person, at Build to name
//! the criteria each task builds, at QA to write the project's delivery steps as Ship's tasks; and
//! at Ship the steps left to take.

use serde_json::json;

use super::super::station_briefs::{at_qa, building, text_at};
use super::super::{approve, gated, moving, prove, started};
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

#[test]
fn at_build_the_brief_says_to_finish_or_drop_every_task_of_the_plan_before_qa_starts() {
    let said = "Make every task of the plan `done`, or drop it with its `reason`";
    assert!(text_at(&building(), "build").contains(said));
    assert!(!text_at(&at_qa(), "qa").contains(said));
}

#[test]
fn at_qa_the_brief_says_what_the_ship_request_waits_for() {
    let text = text_at(&at_qa(), "qa");
    let said = (text.lines())
        .find(|line| line.contains("The ship request waits for"))
        .unwrap_or_else(|| panic!("{text}"));
    for each in [
        "`checks` QA declares",
        "passing at its last run in this cycle of QA",
        "`trace` view recorded in this cycle",
        "open issue",
        "A run in an earlier cycle does not count",
    ] {
        assert!(said.contains(each), "{each}: {said}");
    }
}

/// The delivery step `id` as a task of Ship in the state `state`.
fn step(id: &str, title: &str, state: &str) -> serde_json::Value {
    json!({"id": id, "kind": "task", "stage": "ship", "title": title, "state": state})
}

/// An Assembly at Ship whose ship request the person approved together with two delivery steps
/// and one the agent dropped.
fn at_ship() -> Yard {
    let yard = at_qa();
    prove(&yard);
    let mut dropped = step("announce", "Announce it in the channel", "dropped");
    dropped["reason"] = json!("Nobody reads the channel.");
    let steps = json!([
        step(
            "describe",
            "Describe it with the pull request template",
            "open"
        ),
        step("wait", "Wait for the pull request's checks", "open"),
        dropped,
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
fn at_ship_the_brief_says_to_ask_the_person_to_merge_the_pull_request_and_wait_on_it() {
    let said = "ask the person to merge it, in a `question` of the `ship` stage with the options \
                `Merged` and `Not merged`, and wait on it: nothing else tells you of the merge.";
    let text = text_at(&at_ship(), "ship");
    assert!(
        text.contains("Once the pull request is open and every task of Ship is done or dropped"),
        "{text}"
    );
    assert!(text.contains(said), "{text}");
    assert!(!text_at(&at_qa(), "qa").contains(said));
}

#[test]
fn the_build_brief_of_an_assembly_with_no_split_says_nothing_of_starting_a_sub_assembly() {
    let text = text_at(&building(), "build");
    assert!(!text.contains("ask the person to start it"), "{text}");
    assert!(!text.contains("`Start <name>`"), "{text}");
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
