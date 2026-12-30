//! What the `assembly` skill says of a feature split into sub-assemblies: sizing the work at Intent,
//! proposing the split and the rule each part follows, the main's plan and the start of each
//! sub-assembly, a sub-assembly at Intent and Specify, the gaps its Build raises in the main, and
//! the main after its sub-assemblies.

use super::super::skill::teaches;

#[test]
fn the_assembly_skill_tells_the_agent_to_size_the_work_at_order_from_the_reach_it_estimates() {
    teaches(&[
        "Size the work before you send the intent.",
        "Estimate from the specification and the code the Features, Requirements and criteria the \
         work changes, the parts of the code it touches and the tasks it takes.",
        "give the intent the size as it comes, in its `size`",
        "Size the work with `mcp__loft__yard_assembly`, the `action` `size`, and the reach you \
         estimate as `features`, `requirements`, `criteria`, `parts` and `tasks`.",
    ]);
}

#[test]
fn the_assembly_skill_says_a_part_is_two_segments_a_top_folder_or_the_top_of_the_tree() {
    teaches(&[
        "A part is the first two segments of a changed file's path, such as `src/billing`; the \
         folder at the top of the tree for a file directly in one, such as `docs`; and the top of \
         the tree, once, for the files that lie there; leaving out `spec/` and `.yard/`.",
    ]);
}

#[test]
fn the_assembly_skill_says_the_person_approves_or_changes_the_split_with_the_intent() {
    teaches(&[
        "Where the size is L or XL, propose in the intent a split into sub-assemblies, each with \
         the aims it meets and its own size",
        "The person approves or changes the split with the intent.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_split_work_of_any_size_where_the_person_asks() {
    teaches(&["Split work of any size where the person asks for it."]);
}

#[test]
fn the_assembly_skill_says_a_sub_assembly_is_not_split_again() {
    teaches(&["A sub-assembly is not split again: its intent holds no split."]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_give_each_sub_assembly_aims_its_own_tests_prove() {
    teaches(&[
        "Each sub-assembly delivers a part of the feature that can be measured and that means \
         something on its own.",
        "Give each sub-assembly aims whose criteria its own tests prove",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_split_by_what_the_feature_does_and_not_by_layers() {
    teaches(&[
        "Split the feature by what it does, so that each part does something of what the feature \
         does",
        "Never split it by layers of the code, such as its storage, its service and its screen, \
         which prove nothing apart.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_state_in_hidden_by_how_each_part_is_kept_from_the_users() {
    teaches(&[
        "A part that has merged stays unavailable to the system's users until the main Assembly \
         ships",
        "State in each sub-assembly's `hiddenBy` how its part is kept from the system's users once \
         it merges, as by a switch that is off or an entry point nothing reaches yet.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_prove_a_part_is_kept_from_the_users_and_reach_it_as_they_will()
 {
    teaches(&[
        "Prove with a test that the sub-assembly's part is kept from the system's users, while its \
         other tests reach the part as the users will once it is available",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_plan_the_main_s_own_task_that_makes_the_feature_available_last()
 {
    teaches(&[
        "Plan a task of the main's own, after every sub-assembly's task, that makes the feature \
         available to the system's users and removes what kept each part from them.",
        "Plan one task for each sub-assembly. Name the sub-assembly by its number in the split in \
         the task's `subAssembly`, and every node of its part in the task's `serves`.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_name_in_waits_on_the_sub_assemblies_each_part_builds_on() {
    teaches(&[
        "Name in a sub-assembly's `waitsOn` the numbers of the sub-assemblies before it whose parts \
         its own builds on, and none where it builds on none, so that sub-assemblies that do not \
         build on each other run side by side.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_start_what_reads_as_ready_at_once_and_the_rest_when_ready()
{
    teaches(&[
        "start at once every sub-assembly that a read of the main gives as ready in \
         `yardLog.assembly.starts`, side by side, and each other one when a notice or a read gives \
         it as ready",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_main_to_ask_the_person_to_start_a_sub_assembly_that_waits_on_a_merge()
 {
    teaches(&[
        "A sub-assembly's merge starts no turn of yours, and its notice reaches your session only at \
         its next prompt.",
        "while a sub-assembly waits on another's merge and none is left that you can start, ask the \
         person to start it: send a `question` of the main's `build` stage",
        "with the options `Start <name>`, by its name in the split, and `Hold`, and wait on it.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_main_to_start_what_reads_as_ready_once_the_person_answers_start() {
    teaches(&[
        "Once the person answers `Start <name>`, fetch the base and start each sub-assembly a read \
         of the main gives as ready",
        "Where none is, tell the person which merge the base lacks, and ask again.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_main_to_start_nothing_and_end_the_turn_once_the_person_answers_hold()
 {
    teaches(&["Once the person answers `Hold`, start no sub-assembly and end the turn"]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_leave_a_sub_assembly_that_reads_as_blocked_to_the_person()
{
    teaches(&[
        "Leave a sub-assembly that reads as blocked to the person, who drops it or has it started",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_cut_a_sub_assembly_s_branch_from_the_main_s_base() {
    teaches(&[
        "Cut its branch from the main's base branch, not from the main's branch, since it merges \
         into that base, and make a worktree for the branch.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_start_a_sub_assembly_naming_the_main_s_branch_and_task() {
    teaches(&[
        "Start the sub-assembly in that worktree, naming the main's branch and the task as its \
         parent",
        "Start each sub-assembly with `mcp__loft__yard_assembly`, the `action` `start`, its \
         `parent` the main's branch and the id of the main's task for it, as `<branch>:<task id>`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_hand_each_sub_assembly_to_a_session_or_name_its_worktree()
{
    teaches(&[
        "Hand the sub-assembly to a session of its own in its worktree, or, where the host cannot \
         start one, tell the person the worktree to open it in.",
        "Otherwise give the person each sub-assembly's worktree, to open Claude Code in it.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_cut_a_waiting_sub_assembly_s_branch_once_the_fetched_base_holds_its_merges()
 {
    teaches(&[
        "Start at once each sub-assembly whose part builds on no other's. One whose part builds on \
         another's waits on that one's merge: fetch the base, and cut its branch from the base only \
         once the base, as fetched, holds the merge of each one it waited on.",
    ]);
}

#[test]
fn the_assembly_skill_gives_the_prompt_that_starts_a_sub_assembly_s_session() {
    teaches(&[
        "Start each sub-assembly's session with this prompt, filled in for it:",
        "You run sub-assembly <number>, \"<name>\", of the main Assembly on the branch <main's \
         branch>, for the main's task <task id>. Work in the worktree <worktree>, on the branch \
         <branch>, where the sub-assembly is started. Follow the `assembly` skill from the \
         sub-assembly's brief.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_start_the_session_with_a_tool_for_another_worktree_or_give_the_person_its_prompt()
 {
    teaches(&[
        "Where the session offers one, such as a tool of T3 Code that starts a thread in a \
         worktree, start a session in each sub-assembly's worktree with its prompt.",
        "Otherwise give the person each sub-assembly's worktree, to open Claude Code in it. Give \
         them its prompt as well, to start the session with.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_main_s_agent_to_check_each_pull_request_and_record_a_merge_left_unrecorded()
 {
    teaches(&[
        "Check each sub-assembly's pull request with the forge's own command line at each \
         station's start and between tasks.",
        "Where a pull request merged and its sub-assembly did not record the merge",
        "From the main, record a sub-assembly's merge with `mcp__loft__yard_assembly`, the \
         `action` `pr`, its `task` the id of the main's task for it",
    ]);
}

#[test]
fn the_assembly_skill_says_qa_s_proof_of_a_main_covers_its_whole_approved_spec_diff() {
    teaches(&[
        "A main Assembly's proof covers its whole approved spec diff, its sub-assemblies' parts \
         included.",
        "The main's Build ends once each sub-assembly has merged or been dropped.",
    ]);
}

#[test]
fn the_assembly_skill_says_the_main_s_qa_proves_the_feature_as_the_users_meet_it() {
    teaches(&[
        "Prove the feature as the system's users meet it, once the main's own task has made it \
         available.",
    ]);
}

#[test]
fn the_assembly_skill_says_a_sub_assembly_s_intent_is_the_main_s_with_its_aims() {
    teaches(&[
        "A sub-assembly's intent is the main's, with the aims the split gives it",
        "It starts at Specify, and asks the person nothing there unless its part cannot be held \
         as it stands.",
    ]);
}

#[test]
fn the_assembly_skill_says_a_sub_assembly_whose_view_differs_corrects_the_tree_or_asks_of_the_main()
{
    teaches(&[
        "A view that does not names each node that differs: correct the tree and record the view \
         again, or, where the part itself must change, ask the person in a question of the stage \
         whether to send the main back.",
    ]);
}

#[test]
fn the_assembly_skill_says_a_sub_assembly_s_turn_at_specify_may_end_once_it_asked_the_person() {
    teaches(&[
        "Once you have asked, your turn may end with no approval of the sub-assembly's own.",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_sub_assembly_to_write_its_part_with_the_command_and_send_no_approval()
{
    teaches(&[
        "At Specify, write its part onto the tree with `loft yard assembly part`, which brings each \
         node of it as the main's approved spec diff has it",
        "record the `spec-change` view at the tree's state root, and send no approval",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_sub_assembly_to_name_in_a_gap_the_nodes_of_its_part_it_stands_on() {
    teaches(&[
        "Raise each gap that Build finds in the part, such as a limit the code needs that no \
         criterion states, in the main's Yard Log",
        "a `question` in a stage of the main's Build whose `gap` names the sub-assembly by its \
         number in the split, in `subAssembly`, and the keys of the nodes of its part the gap \
         stands on, in `nodes`.",
    ]);
}

#[test]
fn the_assembly_skill_says_the_person_decides_a_gap_in_the_main_by_sending_it_back_or_setting_it_aside()
 {
    teaches(&[
        "the person decides it in the main, by sending the main back to Specify or by setting the \
         gap aside.",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_sub_assembly_to_raise_a_gap_in_the_main_even_beside_a_decision_of_its_own()
 {
    teaches(&[
        "Raise the gap in the main even where the sub-assembly also records a decision of its own \
         on it, since only the main's Specify changes the part.",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_sub_assembly_to_send_a_gap_in_a_stage_of_the_main_s_build() {
    teaches(&[
        "written in the main's worktree: a `question` in a stage of the main's Build",
        "Send it,",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_sub_assembly_to_go_on_building_without_waiting_on_a_gap() {
    teaches(&[
        "Send it, and go on building without waiting on it: the person decides it in the main",
    ]);
}

#[test]
fn the_assembly_skill_says_a_part_that_needs_a_change_goes_through_the_main_s_specify() {
    teaches(&[
        "A part that needs a change, as Build may find, goes through the main's Specify: tell the \
         person what the part needs, for them to send the main back.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ship_a_main_by_pull_request_where_its_branch_holds_a_commit()
 {
    teaches(&[
        "Where the main's branch holds a commit its base lacks, as its own task or a committed \
         `.yard/` gives it, ship by pull request",
        "Ship a main whose branch holds nothing its base lacks with `mcp__loft__yard_assembly` and \
         the `action` `ship`, once the person approved its ship request.",
    ]);
}
