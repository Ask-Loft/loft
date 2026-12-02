use super::{Input, Mode, Modes, Stretch};
use crate::actor::act::{Agent, Time};

fn at(seconds: u64) -> Time {
    Time::from_unix_seconds(1_800_000_000 + seconds).expect("a time")
}

fn main() -> Agent {
    Agent::main("s-1")
}

fn sub() -> Agent {
    Agent::sub("s-1", "a-1", "reviewer")
}

/// The modes after `inputs`, each applied in turn a second apart.
fn after(inputs: &[(&Agent, Input)]) -> Modes {
    let mut modes = Modes::default();
    for (second, (agent, input)) in (0..).zip(inputs) {
        modes.apply(agent, input.clone(), at(second));
    }
    modes
}

fn stretch(mode: Mode, agent: &Agent, started: u64, ended: Option<u64>) -> Stretch {
    Stretch {
        mode,
        agent: agent.clone(),
        started: at(started),
        ended: ended.map(at),
    }
}

#[test]
fn an_agent_is_in_build_until_a_transition_moves_it() {
    let modes = Modes::default();
    assert_eq!(modes.mode(&main()), Mode::Build);
    assert_eq!(modes.stretches, []);
}

#[test]
fn each_agent_is_told_apart_by_its_host_its_session_and_its_agent_id() {
    let codex = Agent::main_in("codex", "s-1");
    let modes = after(&[(&main(), Input::SpecEdit(None)), (&sub(), Input::PlanSent)]);
    assert_eq!(modes.mode(&main()), Mode::Spec);
    assert_eq!(modes.mode(&sub()), Mode::Plan);
    assert_eq!(modes.mode(&codex), Mode::Build);
    assert_eq!(modes.mode(&Agent::main("s-2")), Mode::Build);
    assert_eq!(
        modes.mode(&Agent::sub("s-1", "a-1", "another type")),
        Mode::Plan
    );
}

#[test]
fn a_stretch_names_its_agent_and_when_it_started_and_ended() {
    let modes = after(&[
        (&sub(), Input::SpecEdit(None)),
        (&sub(), Input::SpecState { changed: false }),
    ]);
    assert_eq!(modes.stretches, [stretch(Mode::Spec, &sub(), 0, Some(1))]);
}

#[test]
fn the_host_s_plan_mode_moves_the_main_agent_to_plan_and_out_of_it() {
    let modes = after(&[
        (&main(), Input::HostPlan(true)),
        (&main(), Input::HostPlan(false)),
    ]);
    assert_eq!(modes.stretches, [stretch(Mode::Plan, &main(), 0, Some(1))]);
}

#[test]
fn the_host_s_plan_mode_heard_twice_starts_one_stretch() {
    let mut modes = after(&[(&main(), Input::HostPlan(true))]);
    assert!(!modes.apply(&main(), Input::HostPlan(true), at(5)));
    assert_eq!(modes.stretches.len(), 1);
}

#[test]
fn a_subagent_s_own_permission_mode_moves_no_agent() {
    let modes = after(&[(&sub(), Input::HostPlan(true))]);
    assert_eq!(modes.mode(&sub()), Mode::Build);
    assert_eq!(modes.mode(&main()), Mode::Build);
    assert_eq!(modes.stretches, []);
}

#[test]
fn the_host_s_plan_mode_entered_in_spec_ends_the_stretch_of_spec() {
    let modes = after(&[
        (&main(), Input::SpecEdit(None)),
        (&main(), Input::HostPlan(true)),
    ]);
    assert_eq!(
        modes.stretches,
        [
            stretch(Mode::Spec, &main(), 0, Some(1)),
            stretch(Mode::Plan, &main(), 1, None),
        ]
    );
}

#[test]
fn the_host_leaving_its_plan_mode_moves_no_agent_in_build_or_spec() {
    let mut modes = Modes::default();
    assert!(!modes.apply(&main(), Input::HostPlan(false), at(0)));
    modes.apply(&main(), Input::SpecEdit(None), at(1));
    assert!(!modes.apply(&main(), Input::HostPlan(false), at(2)));
    assert_eq!(modes.mode(&main()), Mode::Spec);
}

#[test]
fn a_plan_sent_moves_its_sender_to_plan_and_leaves_the_others() {
    let modes = after(&[(&sub(), Input::PlanSent)]);
    assert_eq!(modes.mode(&sub()), Mode::Plan);
    assert_eq!(modes.mode(&main()), Mode::Build);
}

#[test]
fn an_approved_plan_moves_its_agent_to_build() {
    let modes = after(&[(&sub(), Input::PlanSent), (&sub(), Input::PlanApproved)]);
    assert_eq!(modes.stretches, [stretch(Mode::Plan, &sub(), 0, Some(1))]);
}

#[test]
fn an_approval_moves_no_agent_that_is_not_in_plan() {
    let mut modes = after(&[(&main(), Input::SpecEdit(None))]);
    assert!(!modes.apply(&main(), Input::PlanApproved, at(5)));
    assert_eq!(modes.mode(&main()), Mode::Spec);
}

#[test]
fn a_hook_that_still_names_plan_after_the_approval_starts_no_new_stretch() {
    // The adapter reports the host's plan mode only where it changes, so a host that goes on
    // naming `plan` after the approval sends nothing more; the approval moved the agent.
    let modes = after(&[
        (&main(), Input::HostPlan(true)),
        (&main(), Input::PlanApproved),
    ]);
    assert_eq!(modes.mode(&main()), Mode::Build);
    assert_eq!(modes.stretches, [stretch(Mode::Plan, &main(), 0, Some(1))]);
}

#[test]
fn an_edit_under_spec_moves_an_agent_in_build_to_spec() {
    let modes = after(&[
        (&main(), Input::SpecEdit(None)),
        (&sub(), Input::SpecEdit(None)),
    ]);
    assert_eq!(modes.mode(&main()), Mode::Spec);
    assert_eq!(modes.mode(&sub()), Mode::Spec);
}

#[test]
fn an_edit_under_spec_leaves_an_agent_in_plan_in_plan() {
    let mut modes = after(&[(&main(), Input::PlanSent)]);
    assert!(!modes.apply(&main(), Input::SpecEdit(None), at(5)));
    assert_eq!(modes.mode(&main()), Mode::Plan);
}

#[test]
fn spec_ends_only_when_spec_holds_no_change() {
    let mut modes = after(&[(&main(), Input::SpecEdit(None))]);
    assert!(!modes.apply(&main(), Input::SpecState { changed: true }, at(5)));
    assert_eq!(modes.mode(&main()), Mode::Spec);
    assert!(modes.apply(&main(), Input::SpecState { changed: false }, at(6)));
    assert_eq!(modes.stretches, [stretch(Mode::Spec, &main(), 0, Some(6))]);
}

#[test]
fn spec_holding_no_change_moves_no_agent_outside_spec() {
    let mut modes = after(&[(&main(), Input::PlanSent)]);
    assert!(!modes.apply(&main(), Input::SpecState { changed: false }, at(5)));
    assert_eq!(modes.mode(&main()), Mode::Plan);
}

#[test]
fn a_stage_made_active_returns_its_writer_to_build() {
    let modes = after(&[
        (&main(), Input::PlanSent),
        (&main(), Input::StageActive),
        (&main(), Input::SpecEdit(None)),
        (&main(), Input::StageActive),
    ]);
    assert_eq!(
        modes.stretches,
        [
            stretch(Mode::Plan, &main(), 0, Some(1)),
            stretch(Mode::Spec, &main(), 2, Some(3)),
        ]
    );
}

#[test]
fn the_stretches_of_a_mode_leave_out_every_other_mode() {
    let modes = after(&[
        (&main(), Input::PlanSent),
        (&main(), Input::StageActive),
        (&main(), Input::SpecEdit(None)),
        (&main(), Input::StageActive),
    ]);
    let plan: Vec<&Stretch> = modes.stretches_of(Mode::Plan).collect();
    let spec: Vec<&Stretch> = modes.stretches_of(Mode::Spec).collect();
    assert_eq!(plan, [&stretch(Mode::Plan, &main(), 0, Some(1))]);
    assert_eq!(spec, [&stretch(Mode::Spec, &main(), 2, Some(3))]);
    assert_eq!(modes.stretches_of(Mode::Build).count(), 0);
}

#[test]
fn a_stage_made_active_moves_no_agent_in_build() {
    let mut modes = Modes::default();
    assert!(!modes.apply(&main(), Input::StageActive, at(0)));
}

#[test]
fn a_subagent_s_stretch_of_spec_ends_with_its_run() {
    let modes = after(&[(&sub(), Input::SpecEdit(None)), (&sub(), Input::RunEnded)]);
    assert_eq!(modes.stretches, [stretch(Mode::Spec, &sub(), 0, Some(1))]);
}

#[test]
fn a_subagent_s_stretch_of_plan_ends_with_its_run() {
    let modes = after(&[(&sub(), Input::PlanSent), (&sub(), Input::RunEnded)]);
    assert_eq!(modes.stretches, [stretch(Mode::Plan, &sub(), 0, Some(1))]);
}

#[test]
fn a_run_ending_moves_no_main_agent() {
    let mut modes = after(&[(&main(), Input::SpecEdit(None))]);
    assert!(!modes.apply(&main(), Input::RunEnded, at(5)));
    assert_eq!(modes.mode(&main()), Mode::Spec);
}

#[test]
fn the_same_inputs_in_the_same_order_give_the_same_stretches() {
    let inputs = [
        (&main(), Input::SpecEdit(None)),
        (&sub(), Input::PlanSent),
        (&main(), Input::SpecState { changed: false }),
        (&sub(), Input::PlanApproved),
    ];
    assert_eq!(after(&inputs), after(&inputs));
}

fn edit(call: &str) -> Input {
    Input::SpecEdit(Some(call.to_owned()))
}

fn failed(call: &str) -> Input {
    Input::CallFailed(call.to_owned())
}

#[test]
fn an_edit_whose_call_fails_leaves_its_agent_in_build_and_keeps_no_stretch() {
    let modes = after(&[(&main(), edit("c1")), (&main(), failed("c1"))]);
    assert_eq!(modes.mode(&main()), Mode::Build);
    assert_eq!(modes.stretches, []);
}

#[test]
fn only_the_failure_of_the_call_that_moved_an_agent_takes_its_stretch_back() {
    let modes = after(&[
        (&main(), edit("c1")),
        (&main(), edit("c2")),
        (&main(), failed("c2")),
        (&sub(), failed("c1")),
    ]);
    assert_eq!(modes.mode(&main()), Mode::Spec);
    assert_eq!(modes.stretches, [stretch(Mode::Spec, &main(), 0, None)]);
}

#[test]
fn a_failure_takes_back_one_agent_s_stretch_and_keeps_those_started_after_it() {
    let modes = after(&[
        (&main(), edit("c1")),
        (&sub(), edit("c2")),
        (&main(), failed("c1")),
        (&sub(), failed("c2")),
    ]);
    assert_eq!(modes.mode(&main()), Mode::Build);
    assert_eq!(modes.mode(&sub()), Mode::Build);
    assert_eq!(modes.stretches, []);
    let ended = after(&[
        (&main(), edit("c1")),
        (&main(), Input::SpecState { changed: false }),
        (&main(), failed("c1")),
    ]);
    assert_eq!(ended.stretches, [stretch(Mode::Spec, &main(), 0, Some(1))]);
}
