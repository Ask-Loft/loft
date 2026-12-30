//! What the `assembly` skill says of following the base: fetching it, rebasing at Intent and at
//! Build between two tasks, never during one, and asking the person with a base-move question.

use super::super::skill::teaches;

#[test]
fn the_assembly_skill_tells_the_agent_to_fetch_the_base_as_each_station_starts_and_each_task_ends()
{
    teaches(&[
        "`loft` reads the base branch as git last fetched it, and fetches nothing.",
        "Fetch the base at the start of each station and after each task ends.",
        "After each task ends, fetch the base.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_rebase_onto_a_moved_base_at_order_before_the_intent() {
    teaches(&[
        "Rebase onto a moved base at Intent before you send the intent",
        "Fetch the base, and rebase onto it where it moved, before you send the intent.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_never_to_rebase_while_a_task_is_active() {
    teaches(&[
        "and at Build between two tasks, never while a task is active.",
        "Never rebase while a task is active: finish the task first.",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ask_at_specify_qa_and_ship_where_the_move_touches_the_assembly()
 {
    teaches(&[
        "| Specify, QA and Ship | Where the move touches the Assembly, ask the person with a \
         base-move question, and rebase only where they choose a rebase. Where it touches \
         nothing, go on without a rebase. |",
        "A base-move question is a `question` of your stage whose `baseMove` names a commit of \
         the base, with no options: `loft` gives them.",
        "Write a base-move question with `yard_write`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ask_where_a_rebase_changes_what_was_agreed() {
    teaches(&[
        "Ask the person with a base-move question where a rebase brings a change to what the \
         intent or the spec diff agreed",
        "Name the new merge base in its `baseMove`",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_ask_at_build_before_a_move_that_changes_what_was_agreed() {
    teaches(&[
        "Ask the person first where the move changes what was agreed at Build",
        "| Build | Rebase onto it between two tasks, once the active one is done. Where the move \
         changes what the intent or the approved spec diff agreed, ask the person with a \
         base-move question first, and rebase only where they choose a rebase. |",
    ]);
}

#[test]
fn the_assembly_skill_tells_the_agent_to_read_the_options_loft_gives_before_writing_the_context() {
    teaches(&[
        "Write the question without its `context` and without sending it, read the options \
         `loft` gave it, and only then write its `context`, about those options, and send it.",
    ]);
}

#[test]
fn the_assembly_skill_tells_a_main_to_commit_what_its_sub_assemblies_wrote_to_its_yard_log_before_it_rebases()
 {
    teaches(&[
        "In a main Assembly's worktree, the sessions of its sub-assemblies write the main's Yard Log. \
         Where the repository commits `.yard/`, commit those changes before you rebase, so that they \
         do not stop the rebase.",
    ]);
}
