//! What the `assembly` skill says of what each record must hold, of drawing what it sends the
//! person, of naming the criteria each task builds, and of shipping as the agent's configuration
//! and the repository say the project delivers a change.

use super::super::skill::{says, teaches};

#[test]
fn the_assembly_skill_lists_for_each_gate_s_block_its_gate_its_text_and_what_stands_before_it_is_sent()
 {
    says(&[
        "| The intent: an `approval` of `order` | The `gate` `intent-agreed`, its `markdown`, its `size`, and `aims` with at least one `aim`. Each aim and each thing in `leavesOut` gives its `because`. |",
        "| The spec diff: an `approval` of `specify` | The `gate` `spec-approved`, `answers` with one entry for each point of the intent, a decision behind each node that meets no point, and before it in its stage a `spec-change` view of the tree's state root. Its `markdown` is refused. |",
        "| The plan: the `plan` of `build` | The `gate` `plan-approved`, its `markdown`, and a task of `build` that is open and names what it `serves`, in the same batch or before it. |",
        "| The ship request: an `approval` of `ship` | The `gate` `ship-approved`, its `markdown`, a check declared at QA, every check passing at its last run in this visit to QA, a `trace` view recorded in this visit, and no open issue. |",
    ]);
}

#[test]
fn the_assembly_skill_names_the_fields_a_task_a_decision_and_a_pull_request_hold_and_where_each_may_be_left_out()
 {
    says(&[
        "| A `task` of `build` | `serves`, the keys of the spec nodes it serves. A task of another station may leave it out. |",
        "| A `decision` | `takenBy`, and `bearsOn`, the keys of the spec nodes it bears on. One the person took, and any decision at Intent, may leave `bearsOn` out. |",
        "| The pull request | Its address, its number and its state, `open`, `closed` or `merged`; while it is open the commit you pushed, and once merged its merge commit. |",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_drop_a_task_with_its_reason_in_reason() {
    says(&[
        "| A `task` you drop | `reason`, why it is dropped. |",
        "or drop it with its `reason`, before you record\n  the merge",
    ]);
}

#[test]
fn the_assembly_skill_says_where_it_describes_the_spec_diff_that_a_decision_under_spec_decisions_is_a_node_like_any_other()
 {
    teaches(&[
        "Record none that only repeats what a criterion says. A decision of the specification that \
         the spec diff adds or changes under `spec/decisions/` is a node like any other: name it \
         under a point, or in the `bearsOn` of a decision of the Assembly.",
    ]);
}

#[test]
fn the_assembly_skill_says_where_it_describes_a_summary_that_it_holds_no_id_and_no_stage() {
    teaches(&[
        "write a `summary` that names the `run` by its key and says in its `markdown` what the run \
         found. A summary is no block: it holds its `kind`, the key of its `run` and its \
         `markdown`, and neither an `id` nor a `stage`.",
    ]);
}

#[test]
fn the_assembly_skill_says_where_it_describes_a_task_that_loft_records_its_commit_cycle_and_repeats()
 {
    teaches(&[
        "Make a task done once the commit that completes it is made, so that it records that \
         commit. Write no `commit`, `cycle` or `repeats`: `loft` records that commit, the task's \
         cycle and the version it repeats.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_finish_or_drop_every_task_of_the_plan_before_qa() {
    says(&[
        "Make every task of the plan done, or drop it, before you make a stage of QA active:",
        "a task left open or active keeps the Assembly at Build",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_claude_code_agent_that_its_own_list_is_no_plan_and_its_plan_mode_serves_the_gate()
 {
    says(&[
        "A task you create with\n`TaskCreate` is a step of your own: it names no spec node, so it is no task of the plan",
        "A plan you present with `ExitPlanMode` at Build serves `plan-approved`: write its\ntasks first",
    ]);
}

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
        "Draw in the intent, the plan and the ship request wherever they describe such a shape",
        "in a\n  question's `context` where the choice turns on one",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_put_the_diagram_after_the_opening_words_and_repeat_nothing()
 {
    says(&[
        "Put the diagram right after the opening words.",
        "Write nothing the diagram already says",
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
fn the_assembly_skill_tells_the_agent_to_plan_no_ship_task_after_the_merge_which_closes_them() {
    teaches(&[
        "Plan no task for a step after the merge, such as bringing the local base branch up to \
         date: recording the merge closes the Ship stage and its tasks.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ask_the_person_to_merge_the_open_pull_request_and_wait() {
    teaches(&[
        "Once the pull request is open and every task of Ship is done or dropped, ask the person to \
         merge it, in a `question` of the `ship` stage with the options `Merged` and `Not merged`, \
         and wait on it: nothing else tells you of the merge.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_read_the_merge_from_the_forge_once_the_person_answers_merged()
 {
    teaches(&[
        "On `Merged`, read it from the forge; where it reports no merge, say what it reports and ask \
         again.",
        "Once the forge's command line reports the pull request merged, record the merge",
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
    teaches(&["Where you find no guidance, write no task: ship by pull request alone."]);
}

#[test]
fn the_assembly_skill_says_to_open_the_plan_with_a_diagram_of_the_parts_that_are_built() {
    says(&[
        "Open the plan with what you build: a diagram of the parts that are built and how they connect.",
    ]);
}

#[test]
fn the_assembly_skill_says_to_mark_each_part_of_the_plan_s_diagram_by_what_becomes_of_it() {
    says(&["Mark\n  each part as new, changed, replaced or left as it is."]);
}

#[test]
fn the_assembly_skill_says_to_check_what_the_plan_says_of_today_s_code_against_the_code() {
    says(&["Check what the plan says of today's code against the code."]);
}

#[test]
fn the_assembly_skill_says_to_name_the_existing_parts_the_plan_builds_on_or_replaces() {
    says(&["Name the existing parts that the plan\n  builds on or replaces"]);
}

#[test]
fn the_assembly_skill_says_to_give_the_order_of_the_tasks_in_a_sentence() {
    says(&["Give the order of the tasks in a sentence, and not in a diagram"]);
}

#[test]
fn the_assembly_skill_says_to_build_a_part_two_agents_need_before_their_work_splits() {
    says(&["Build a\n  part that two agents need before their work splits."]);
}
