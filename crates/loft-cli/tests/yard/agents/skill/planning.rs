//! The `yard` skill's habits of the specification and the plan: a change to `spec/` approved before
//! it is committed, the build planned in plan mode at the start of each branch, the person's
//! decision of the plan awaited and carried out, and large work split into reviewed waves.

use super::says;

#[test]
fn the_yard_skill_tells_the_agent_to_have_the_person_approve_a_spec_change_before_it_is_committed()
{
    says(&[
        "send an `approval` of the change right after its `spec-change` block, in the same stage",
        "revise `spec/` without committing it, then record a new `spec-change` block and send a new approval right after it",
        "Commit `spec/` once the person approves the change, and not before",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_plan_the_build_in_plan_mode_once_the_spec_change_is_approved()
{
    says(&[
        "Once the person has approved a change to `spec/` and it is committed, call `EnterPlanMode` before you write any code of the build",
        "present the build as a plan with `ExitPlanMode`, worked out from the specification the person approved",
        "The build begins only once the person approves that plan",
        "revise in plan mode with their reason",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_wait_on_a_plan_the_host_ended_before_the_person_decided_it() {
    says(&[
        "Where the host ends `ExitPlanMode` before the person decided the plan",
        "wait with `yard_wait` on the submission its result names",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_carry_out_a_plan_approved_on_the_page_while_the_host_reports_plan_mode()
 {
    says(&[
        "Claude Code may go on reporting plan mode after the person approves the plan on the page",
        "carry the plan out all the same",
        "Your first call that asks for permission is allowed, and the session goes on in auto mode",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_plan_again_only_the_steps_a_later_requirement_change_touches()
{
    says(&[
        "commit the change to `spec/` and record its `spec-change` view before you write any code that meets it",
        "present with `ExitPlanMode` only the steps whose criteria the change touches",
        "The steps of the approved plan that the change leaves untouched stand, and are not presented again",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_plan_at_the_start_of_each_branch_that_builds() {
    says(&[
        "When work that builds a change begins on a branch, each wave's branch included, plan the branch's work before you write any of its code",
        "Where the specification changes first, that plan is the build's plan, once the change is approved and committed",
        "A session that resumes or continues a branch whose plan is approved goes on with that plan",
        "At the start of a branch that builds a change, call `EnterPlanMode` before its first code",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_propose_waves_for_large_work() {
    says(&[
        "Work that spans more than one subsystem, or more than eight tasks, is large",
        "Propose splitting it into waves in the plan of a parent branch; the person's approval of that plan approves them",
        "Each wave runs on a branch cut from the parent branch, with a Yard Log of its own",
        "The parent's Yard Log keeps one stage for each wave, active while the wave runs and done once it is merged",
        "closes its Yard Log, then merges into the parent branch",
        "The parent merges into its own base after the last wave",
    ]);
}

#[test]
fn the_yard_skill_tells_the_agent_to_end_each_wave_with_a_review() {
    says(&[
        "End each wave with a review of the wave's changes as its last task",
        "Fix the review's confirmed findings as `regular` tasks and list them in the stage's issue note",
        "Ask the person, as one decision point, about the findings you dispute or that would change the scope",
        "A wave's review is `/simplify`, then `/code-review`",
    ]);
}
