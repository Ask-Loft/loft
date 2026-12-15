//! What the `assembly` skill says of drawing what it sends the person, of naming the criteria each
//! task builds, and of shipping as the agent's configuration and the repository say the project
//! delivers a change.

use super::super::skill::says;

#[test]
fn the_assembly_skill_names_the_diagram_for_each_shape_and_a_table_for_what_is_compared() {
    says(&[
        "| The states of a thing, and what moves it from one to the next | `stateDiagram-v2` |",
        "| The steps of a flow and where it branches, or what depends on what | `flowchart` |",
        "| Who calls whom, in what order | `sequenceDiagram` |",
        "| Cases, options, or before and after, compared | a Markdown table |",
    ]);
}

#[test]
fn the_assembly_skill_asks_for_diagrams_in_all_that_it_sends_the_person() {
    says(&[
        "Draw in the intent, the approval of the spec diff, the plan and the ship request wherever they",
        "in a question's `context` where the choice turns on one",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_open_with_the_decision_then_the_diagram_and_repeat_nothing()
 {
    says(&[
        "Open with one or two sentences that say what the person decides, then the diagram.",
        "Write nothing\n  the diagram already says",
    ]);
}

#[test]
fn the_assembly_skill_says_that_work_with_no_such_shape_needs_no_diagram() {
    says(&["Work with none of these shapes, such as a reworded message, needs no diagram."]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_leave_no_criterion_of_the_spec_diff_without_a_task() {
    says(&[
        "Name in a task's `serves` the criteria it builds",
        "leave no\n  criterion the spec diff adds or changes without a task of the plan",
        "the page leads from each\n  criterion to the tasks that name it, and back",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_find_the_delivery_guidance_before_the_ship_request() {
    says(&[
        "Find how the project delivers a change before you send the ship request.",
        "delivering a feature, of how a pull request is\n  named, described and reviewed, and of what must pass before and after it is opened",
        "Look in each of these places, at\nBuild for what reviews the change and at QA for how the project delivers one:",
        "such as a `CLAUDE.md` that says how the\nteam delivers a feature",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_write_each_delivery_step_as_an_open_task_the_request_names()
 {
    says(&[
        "Write each step of that guidance that bears on this change as an open `task` of the `ship` stage",
        "its `detail` naming where the guidance stands",
        "and take each step you wrote as a task",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_run_what_must_pass_before_a_pull_request_as_a_check_of_qa()
{
    says(&["Run what must\n  pass before it is opened as a check of QA."]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_work_the_delivery_steps_in_order_and_finish_before_the_merge()
 {
    says(&[
        "Work the tasks of the `ship` stage in their order, one active at a time",
        "with the skill or subagent it names",
        "before you record\n  the merge: a shipped Assembly takes no more records",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_leave_out_a_merging_step_and_ask_before_one_not_named() {
    says(&[
        "Leave out a step that merges or that changes `spec/`.",
        "Name in it each step of the guidance you left out, with your reason.",
        "before any step the ship request did not name",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_have_the_person_send_back_a_change_the_pull_request_asks_for()
 {
    says(&[
        "Where the pull request's checks or its review ask for a change to the code, do not make it at\n  Ship",
        "ask them to send the Assembly back to the station that\n  makes it",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ship_by_pull_request_alone_where_it_finds_no_guidance() {
    says(&["Where you find no guidance, write no task:\n  ship by pull request alone."]);
}
