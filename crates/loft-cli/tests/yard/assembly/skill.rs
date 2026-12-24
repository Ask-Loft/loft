//! The `assembly` skill, composed for Claude Code: one `SKILL.md` of at most 500 lines whose
//! frontmatter holds its name and description alone, beside the references it links, whose shared
//! source names no host, and which teaches the start, Intent, Specify, the wait at each gate and
//! sending an Assembly back.

use std::fs;

use crate::common::skill::disclosure::{disclosed, names};
use crate::common::workspace;

const SKILL: &str = "plugins/claude/loft/skills/assembly";
const SOURCE: &str = "crates/loft-cli/skill/assembly";

fn read(path: &str) -> String {
    fs::read_to_string(workspace().join(path)).unwrap_or_else(|_| panic!("no {path}"))
}

/// The Claude package's `SKILL.md`.
fn skill() -> String {
    read(&format!("{SKILL}/SKILL.md"))
}

/// The skill's frontmatter, by its lines between the `---` lines.
fn frontmatter() -> Vec<String> {
    skill()
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(head, _)| head.lines().map(str::to_owned).collect())
        .expect("a frontmatter between --- lines")
}

fn description() -> String {
    frontmatter()
        .iter()
        .find_map(|line| line.strip_prefix("description: ").map(str::to_owned))
        .expect("a description")
}

/// Holds the skill to each phrase.
pub(super) fn says(phrases: &[&str]) {
    let text = skill();
    for phrase in phrases {
        assert!(
            text.contains(phrase),
            "the assembly skill does not say: {phrase}"
        );
    }
}

/// Holds the package, its references included, to each phrase, read with every run of white
/// space one space.
pub(super) fn teaches(phrases: &[&str]) {
    let text = disclosed(&format!("{SKILL}/SKILL.md"), &format!("{SKILL}/references"));
    for phrase in phrases {
        assert!(
            text.contains(phrase),
            "the assembly skill does not say: {phrase}"
        );
    }
}

#[test]
fn the_assembly_skill_is_one_skill_md_of_at_most_500_lines_beside_the_references_it_links() {
    assert_eq!(names(SKILL), ["SKILL.md", "references"]);
    let references = names(&format!("{SKILL}/references"));
    assert_eq!(references, ["following-the-base.md", "split-features.md"]);
    for reference in references {
        let link = format!("](references/{reference})");
        assert!(
            skill().contains(&link),
            "SKILL.md does not link {reference}"
        );
    }
    let lines = skill().lines().count();
    assert!(lines <= 500, "{lines} lines");
    let fields: Vec<String> = frontmatter()
        .iter()
        .map(|line| line.split_once(':').unwrap().0.to_owned())
        .collect();
    assert_eq!(fields, ["name", "description"]);
    assert_eq!(frontmatter()[0], "name: assembly");
}

#[test]
fn the_assembly_skill_s_description_names_the_words_that_ask_for_an_assembly() {
    let description = description();
    for words in [
        "\"start an assembly\"",
        "\"new assembly\"",
        "invokes this skill",
    ] {
        assert!(description.contains(words), "{words}");
    }
}

#[test]
fn the_assembly_skill_s_description_names_a_repository_that_uses_loft() {
    let description = description();
    assert!(description.contains("in a repository that uses Loft"));
    assert!(description.contains("It does not apply in any other repository"));
}

#[test]
fn the_shared_assembly_source_names_no_host_or_native_tool() {
    let shared = disclosed(
        &format!("{SOURCE}/SKILL.md"),
        &format!("{SOURCE}/references"),
    );
    let lower = shared.to_ascii_lowercase();
    for native in ["claude", "codex", "mcp__", "yard_", "/loft:"] {
        assert!(!lower.contains(native), "shared source names {native}");
    }
}

#[test]
fn the_assembly_skill_tells_the_agent_to_start_at_once_before_studying_or_asking() {
    says(&[
        "start it at once, before you study the work or ask about",
        "Claude Code offers this skill as the command `/loft:assembly`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_cut_the_branch_with_git_switch_and_start_with_the_tool() {
    says(&[
        "Cut the Assembly's branch from the branch you are on with `git switch -c <branch>`",
        "keeps any uncommitted work in the working tree",
        "Start the Assembly with `mcp__loft__yard_assembly`, the `action` `start`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_name_the_branch_as_the_repository_names_its_branches() {
    says(&["Name the branch as the repository names its"]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_give_the_person_the_name_the_short_key_and_the_page() {
    says(&[
        "Give the person the Assembly's name, the short form of its key and the address of the page",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_study_first_and_ask_each_order_question_in_its_stage() {
    says(&[
        "Study the code and the specification before you ask",
        "Ask each question of Intent as a `question` of the `order` stage",
        "Change nothing under `spec/`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_send_the_intent_as_the_approval_of_intent_agreed() {
    says(&[
        "Its `markdown` says why the work is done: the problem, who has it",
        "Open with it, in at most 60 words, in the present tense",
        "send the intent as the `approval` of the `order` stage that serves the gate\n  `intent-agreed`",
    ]);
}

#[test]
fn the_assembly_skill_says_an_agreed_intent_changes_only_once_sent_back_to_order() {
    says(&["An agreed intent changes only once the person sends the Assembly back to Intent"]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_write_each_stage_under_its_station() {
    says(&[
        "Write each stage you open under the station it belongs to",
        "`order`",
        "`specify`",
        "`build`",
        "`qa`",
        "`ship`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_end_its_turn_when_the_assembly_moves_on_to_a_new_cycle() {
    says(&[
        "End your turn when the Assembly moves on to a new cycle",
        "once the gate that ends your station\npasses, once you make active a stage of the next station",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_end_that_turn_as_a_hand_off_that_asks_the_person_nothing()
{
    says(&[
        "End that turn as a hand-off",
        "ask the person nothing",
        "the next station starts by itself from its brief",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_work_at_a_station_from_its_brief() {
    says(&[
        "Work at a station from its brief",
        "read earlier stations in Yard Log only where the work needs them",
    ]);
}

#[test]
fn the_assembly_skill_says_only_the_person_passes_a_gate_even_for_an_empty_spec_diff() {
    says(&[
        "Only the person passes a gate",
        "Wait for\neach gate, even for a spec diff that changes nothing",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_wait_only_at_a_gate_and_go_on_where_none_stands() {
    says(&[
        "Wait for the person only at a gate.",
        "Where no gate stands before the next station, go on to it",
        "without asking once the work of your station is done.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_find_the_blast_radius_before_writing_the_change() {
    says(&[
        "Find the blast radius before you write the change",
        "name the existing nodes the work changes or\n  removes, and each decision it supersedes or retires",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ask_corner_cases_at_specify_and_record_what_decisions_bear_on()
 {
    says(&[
        "Ask each corner case as a `question` of the `specify` stage",
        "record each decision with the\n  spec nodes it bears on, in its `bearsOn`",
        "A case in which a point of the intent would not hold,\n  such as a link shared before the change, is never yours to decide.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_record_the_spec_change_view_then_send_the_spec_diff() {
    says(&[
        "record the `spec-change` view at the tree's state root, with no\n  `note`",
        "send the spec diff as the `approval` of the `specify` stage that serves the gate\n  `spec-approved`",
        "Change `spec/` only at Specify",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ask_for_approval_naming_the_nodes_where_the_spec_already_holds_the_intent()
 {
    says(&[
        "Where the specification already holds what the agreed intent asks for, change nothing",
        "and still record the `spec-change` view and send the `approval` that serves",
        "Name in its answer the nodes that hold each point",
        "Build and QA read that approval as the spec diff",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_send_back_with_the_station_and_the_person_s_reason() {
    says(&[
        "Only the person sends an Assembly back",
        "a return names the earlier station and the reason the person gives",
        "Send the Assembly back with `mcp__loft__yard_assembly`, the `action` `back`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_stop_while_paused_and_read_yard_log_once_resumed() {
    says(&[
        "Only the person pauses an Assembly",
        "Stop, and tell the person it is paused and how",
        "Once it is resumed, read Yard Log before anything else.",
        "Take up the answers given while it was",
        "check whether the branch moved since the pause",
        "reads as paused by an interruption",
        "your next command on it records the interruption",
        "resume it with the `action` `resume`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_send_the_plan_as_the_plan_of_plan_approved_with_its_tasks()
{
    says(&[
        "Send the plan as the `plan` of the `build` stage that serves the gate `plan-approved`",
        "each naming the spec nodes it serves",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_work_one_task_at_a_time_and_finish_it_with_its_commit() {
    says(&[
        "work through the tasks: each agent makes one task active at a time",
        "Making a second one active while yours is active is refused",
        "Make a task done once\n  the commit that completes it is made",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_that_subagents_may_work_tasks_in_parallel_each_asking_in_its_task_s_stage()
 {
    says(&[
        "Hand the tasks that do not depend on each other to subagents, which work them in parallel",
        "questions in the stage of its task",
        "while the others go on",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_record_a_decision_it_takes_alone_as_its_own() {
    says(&[
        "Record each decision you take alone",
        "as the agent's, with `takenBy` `agent` and the spec nodes it bears on",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_declare_each_command_that_checks_the_work_before_running_it()
 {
    says(&[
        "Declare each command that checks the work",
        "as a check of the\n  stage before running it",
        "list it in the stage's `checks` as you will type it",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_how_to_run_a_declared_check_so_that_its_run_is_recorded() {
    says(&[
        "Run a declared check exactly as you declared it, in the foreground, as the last command of the\n  \
         call, so that the call's exit code is the check's",
        "no run of it is recorded: redirect its output\n  to a file to read it",
        "open the call with `set -o pipefail` where you pipe it",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_go_on_to_qa_without_asking_once_every_task_is_done_and_the_review_s_findings_are_fixed()
 {
    says(&[
        "Once every task of the plan is done and the review's findings are fixed, mark the `build` stage\n  done and make the `qa` stage active",
        "without asking the person: no gate stands\n  between Build and QA.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_review_the_change_at_build_with_what_the_agent_s_configuration_and_the_repository_define()
 {
    says(&[
        "Once every task of the plan is done, review the change before it leaves Build.",
        "the skills, subagents and rules that bear on the project, wherever the agent and the repository",
        "Hold the change to each rule that bears on it,",
        "- the skills and subagent types the session offers, the plugins' included;",
        "- under `CLAUDE_CONFIG_DIR`, or `~/.claude` where it is unset: `CLAUDE.md`, and the skills,",
        "- in the repository: each `CLAUDE.md` and `CLAUDE.local.md`, at any depth, and each `.claude/`",
        "`.claude/settings.json` and `.claude/settings.local.json`: the plugins they enable and the",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_run_the_code_review_skill_where_nothing_it_found_reviews_the_change()
 {
    says(&[
        "and the review the host offers by\n  default where none of them reviews the change",
        "Where none of them reviews the\nchange, run the `code-review` skill on the branch's changes against its base branch.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_record_each_review_as_a_review_task_of_the_agent_that_makes_it()
 {
    says(&[
        "Record each review as a task of the `build` stage with `type: review`, assigned to the agent that\n  makes it",
        "It names no spec node in `serves`, since it reads the whole\n  change.",
    ]);
}

#[test]
fn the_assembly_skill_says_a_subagent_s_tokens_count_toward_a_review_once_it_has_claimed_the_task()
{
    says(&[
        "The tokens of a subagent count toward the review's task once the subagent has claimed it,\n  and else toward the stage alone.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_fix_each_finding_of_build_s_review_or_record_why_it_is_wrong()
 {
    says(&[
        "Fix each finding of the review, with a commit, and keep it with its fix in the stage's note of\n  issues",
        "Record a finding you judge wrong as a decision you take alone,\n  with your reason in its `consequence`.",
    ]);
}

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
fn the_assembly_skill_tells_the_agent_to_send_the_ship_request_only_once_qa_passes_with_no_open_issue()
 {
    says(&[
        "Send the ship request",
        "only once every check of QA passes on its last run in this visit and no issue is open",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_open_the_pull_request_with_the_forge_and_record_it() {
    says(&[
        "Push the branch and open a pull request into the base branch with the forge's own command line.",
        "Record the pull request with `mcp__loft__yard_assembly`, the `action` `pr`",
    ]);
}

#[test]
fn the_assembly_skill_says_a_ship_request_sent_again_updates_the_same_pull_request() {
    says(&[
        "A ship request sent again after the Assembly was\n  sent back updates the same pull request",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_merge_nothing_and_record_the_merge_the_forge_reports() {
    says(&[
        "Merge nothing yourself",
        "Once the forge's command line reports the pull request merged, record the merge",
    ]);
}

#[test]
fn the_assembly_skill_says_dropping_is_final() {
    says(&["Only the person drops an Assembly", "Dropping is final"]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_close_the_pull_request_of_a_drop_and_record_its_closing() {
    says(&[
        "Close an open pull request of the Assembly with the forge's own command line, and record its\n  closing",
        "Record the pull request with `mcp__loft__yard_assembly`, the `action` `pr`",
        "record its closing with the `state` `closed`",
        "Drop the Assembly with `mcp__loft__yard_close` and the person's reason as `drop`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_commit_and_push_the_drop_where_yard_is_committed() {
    says(&["Where the repository commits `.yard/`, commit the drop onto the branch and push it"]);
}

#[test]
fn the_assembly_skill_says_a_rejection_names_the_station_to_revise_in() {
    says(&[
        "A rejection names the station to work in next",
        "revise the work\nthere",
    ]);
}
