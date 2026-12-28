//! How the Assembly skill guides QA from the declared checks to the ship request.

use super::super::skill::says;

#[test]
fn the_assembly_skill_tells_the_agent_at_qa_to_run_the_agent_guide_s_gate_as_checks_and_record_the_proof()
 {
    says(&[
        "Find the gate the project's agent guide names",
        "declare each as a check of the `qa`\nstage",
        "record the proof as a `trace` view of the `qa` stage",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_summarize_each_run_of_qa_naming_the_tests_that_failed() {
    says(&["After each run, write a `summary` of it that names the tests that failed."]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_run_each_check_again_every_time_the_assembly_comes_back_to_qa()
 {
    says(&[
        "Run each check again every time the Assembly comes back to QA",
        "Where you work in a new stage of QA, declare the checks in\n  its `checks` again first",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_record_findings_as_a_view_and_a_review_s_as_issues() {
    says(&[
        "Record what `loft check` finds as a `findings` view",
        "Where the agent guide asks for a review,\n  review the change and raise each of the review's findings as an issue.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_raise_each_failure_as_an_issue_and_close_a_review_s_with_its_commit()
 {
    says(&[
        "Raise each failed run or finding as an issue",
        "Write no options",
        "wait\n  for the person's answer",
        "Close a review's finding with a task that names the issue in `closes`",
        "so that it records that commit",
    ]);
}

#[test]
fn the_assembly_skill_groups_unproven_criteria_by_reason_before_ship() {
    says(&[
        "A Feature or Interface criterion needs at least one linked test without an on-demand marker.",
        "read `yardLog.assembly.qa.proof`",
        "Before the ship request, raise one issue per reason",
        "Name each criterion that does not pass and why in `review`",
    ]);
}

#[test]
fn the_assembly_skill_refreshes_the_proof_after_a_fix_in_build() {
    says(&[
        "Back at Build, add a test that runs by default",
        "After any fix, record a new `trace` view at QA",
    ]);
}

#[test]
fn the_assembly_skill_closes_an_on_demand_issue_at_qa_and_discloses_the_result_at_ship() {
    says(&[
        "At QA, run each marked test separately",
        "Record each result in the task's `detail`",
        "name the issue in `closes` and mark the task done",
        "No new commit is needed",
        "In the ship request, name the criteria that still read as unproven",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_send_the_ship_request_only_once_qa_passes_with_no_open_issue()
 {
    says(&[
        "Send the ship request",
        "only once every check of QA passes on its last run in this visit and no issue is open",
    ]);
}
