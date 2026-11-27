//! Each agent's mode as the session's events give it (the Feature "Keep each agent's mode"): the
//! input each event tells the mode machine, which the page server folds as events arrive and a
//! guard replays from the session's event log.

use yardlog::modes::Input;

use super::event::Event;

/// What `event` tells the mode machine, where it tells it anything: the host's plan mode, the
/// person's approval of a plan, a plan sent, a stage made active, an edit under `spec/`, whether
/// `spec/` holds a change and a subagent's run ending.
pub fn input(event: &Event) -> Option<Input> {
    Some(match event.kind.as_str() {
        "plan.start" => Input::HostPlan(true),
        "plan.approved" => Input::PlanApproved,
        // An approval recorded before `plan.approved` was its own kind.
        "plan.end" if event.by_person() => Input::PlanApproved,
        "plan.end" => Input::HostPlan(false),
        "plan.sent" => Input::PlanSent,
        "stage.active" => Input::StageActive,
        "tool.start" if event.edits_spec() => Input::SpecEdit,
        "spec.state" => Input::SpecState {
            changed: event.posted["changed"].as_bool()?,
        },
        "subagent.end" => Input::RunEnded,
        _ => return None,
    })
}
