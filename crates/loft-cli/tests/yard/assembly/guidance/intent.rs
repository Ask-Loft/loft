//! What the `assembly` skill says of the intent and of the spec diff's answer to it: to settle why
//! the work is wanted, to write each aim with its reason, and to name the nodes that meet each
//! point in place of prose.

use super::super::skill::says;

#[test]
fn the_assembly_skill_tells_the_agent_to_record_the_request_first_in_the_person_s_own_words() {
    says(&[
        "Record the person's request first, as a `note` of the `order` stage titled \"The request\", in\n  their own words and nothing else.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_settle_why_before_how_with_the_likely_reasons_as_options()
{
    says(&[
        "Settle why the work is wanted before how it is done.",
        "Where the person named no problem, or not\n  what the problem costs the product's users, ask them",
        "with the reasons you think likely as the\n  options",
    ]);
}

#[test]
fn the_assembly_skill_says_an_unconfirmed_reason_is_a_guess_to_confirm_in_one_question() {
    says(&[
        "A reason only you have given, in a note, a mock-up or an option, is a guess until the person\n  confirms it: to pick an option confirms the choice, not your reason for it.",
        "Confirm all such\n  reasons in one `question`, its `context` a table of each aim, and each thing left out, beside the\n  reason you propose",
    ]);
}

#[test]
fn the_assembly_skill_says_an_aim_is_told_met_from_the_finished_work_and_names_each_choice_made() {
    says(&[
        "Write each aim so that looking\n  at the finished work tells whether it is met",
        "\"no longer looks like X\" and \"half as bright as\n  now\" do not",
        "Name every choice the person made, in the words they chose it by, and no detail they\n  did not choose.",
    ]);
}

#[test]
fn the_assembly_skill_says_a_reason_ties_the_aim_to_the_problem_in_at_most_20_words() {
    says(&[
        "A `because` says in at most 20 words why the problem is not solved without the aim.",
        "Where the\n  person, asked for the reason, gave none but that they prefer it, write \"The person's choice.\"",
    ]);
}

#[test]
fn the_assembly_skill_says_to_write_the_intent_and_its_answer_for_a_reader_who_was_not_there() {
    says(&[
        "Write the intent, and Specify's answer to it, for a reader who comes to the work a year from now and\nknows nothing of how they were written.",
        "Write about the product and its users: tell no history of the\nwork",
        "say no word to the reader and name no next step",
    ]);
}

#[test]
fn the_assembly_skill_names_the_loft_spec_skill_s_review_workflow_for_the_spec_diff() {
    says(&["review it by the `loft-spec`\n  skill's `references/reviewing.md`"]);
}

#[test]
fn the_assembly_skill_says_to_have_a_subagent_that_did_not_write_the_change_review_it() {
    says(&["Before you send it, have a subagent that did not write the change review it"]);
}

#[test]
fn the_assembly_skill_says_to_give_the_reviewer_the_base_and_the_intent_and_no_judgment() {
    says(&[
        "Give it the branch the Assembly is merged into, as the base, and the agreed intent, and no judgment\n  of your own on the change",
    ]);
}

#[test]
fn the_assembly_skill_says_to_write_one_requirement_for_each_obligation_of_an_aim() {
    says(&["Turn each aim into the obligations it holds, and write one Requirement for each."]);
}

#[test]
fn the_assembly_skill_says_an_aim_s_words_are_not_a_requirement_s_statement() {
    says(&["An aim's words\n  are not a Requirement's statement"]);
}

#[test]
fn the_assembly_skill_says_to_fix_what_the_review_finds_before_the_spec_diff_is_sent() {
    says(&["and fix what the review finds"]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_hold_the_change_against_each_point_before_it_is_sent() {
    says(&[
        "Hold the change against the intent before you send it, point by point",
        "against\n  an aim's reason",
        "close\n  it in `spec/`, or ask the person. Never only mention it.",
    ]);
}

#[test]
fn the_assembly_skill_says_which_nodes_to_name_under_a_point_and_to_send_no_markdown() {
    says(&[
        "Send the spec diff with its answer to the intent, and no `markdown`.",
        "Name a Requirement where all its criteria serve the point, and the criteria\n  otherwise.",
        "Name a node the change leaves as it is only where the point would not be met without it",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_record_the_decision_behind_each_node_no_point_asks_for() {
    says(&[
        "Record the decision behind each node that no point asks for, with the node in its `bearsOn`",
        "Record none that only repeats what a criterion says.",
    ]);
}

#[test]
fn the_assembly_skill_says_to_leave_open_at_most_three_things_the_person_could_reject_over() {
    says(&[
        "Name in `open` at most three things the change leaves open on purpose",
        "each one the person could\n  reject the finished work over, and none that the intent leaves out",
    ]);
}

#[test]
fn the_assembly_skill_says_to_write_each_reason_of_the_answer_in_at_most_20_words() {
    says(&["Write each `because` in at most 20 words that do not restate the nodes' own."]);
}
