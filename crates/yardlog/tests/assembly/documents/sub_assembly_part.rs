//! A sub-assembly's part of its main's approved spec diff, accepted in the main: a batch whose
//! `spec-change` view the caller found holding the part, recorded at the tree's state root, passes
//! the sub-assembly's gate spec approved by the person's approval of the main's spec diff, ending
//! its cycle at Specify as accepted in the main, pinning the view by its state root alone,
//! and starting its cycle at Build; any other view passes nothing. A spec diff the sub-assembly
//! sends of its own is refused. Its main agent's turn in `spec` is kept going once until the gate
//! passes, the agent sends the person a submission after its latest view, or the main is sent
//! back after it; the steps name the view to record or each node that differs and the main's
//! Specify, and never an approval of the sub-assembly's own.

use serde_json::{Value, json};
use yardlog::assembly::gates::{self, GateState};
use yardlog::assembly::sub_assemblies::reach::MainHold;
use yardlog::assembly::{Facts, HeldPart, parts};
use yardlog::guards::{Action, Breach, Facts as Judged, Gate, Rule, SubPart, judge};
use yardlog::modes::Mode;
use yardlog::record::assembly::{Ending, MainReturn, Pin};
use yardlog::record::body::Status;
use yardlog::record::datum::Datum;
use yardlog::record::keys::ReturnKey;
use yardlog::record::line::GateId;
use yardlog::write::reached::hold;
use yardlog::{Actor, Channel, YardLog};

use super::sub_assembly_start::{main_planned, recorded_sub, started_sub};
use crate::assembly::refusals::{refused_sent, says};
use crate::assembly::{STATE_ROOT, facts, send, stage_of, try_write_given, view};
use crate::common::{
    answer, at, context, handle, inputs, main_agent, person, question, recorded, subagent,
};

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

fn spec_approved() -> GateId {
    GateId::parse("spec-approved").unwrap()
}

#[test]
fn a_view_holding_the_part_at_the_state_root_passes_spec_approved_by_the_main_s_approval() {
    let mut main = main_planned();
    let sub = recorded_sub(&mut main);
    let accepted = parts::taken(&main, &sub).unwrap().accepted;
    let held = |view: &str| HeldPart {
        view: handle(view),
        accepted: accepted.clone(),
    };
    let write = |sub: &mut YardLog, given: &Facts, seconds: u64| {
        let batch = json!([view(&format!("view-{seconds}"), "specify")]);
        let context = context(&main_agent(), seconds);
        try_write_given(sub, &batch, &context, given).unwrap();
    };
    let mut unheld = sub.clone();
    write(&mut unheld, &facts(), 30);
    let elsewhere = Facts {
        state_root: Some("another".to_owned()),
        part: Some(held("view-31")),
        ..facts()
    };
    write(&mut unheld, &elsewhere, 31);
    assert_eq!(at_station(&unheld), "specify");
    assert_eq!(
        gates::state(&unheld, &spec_approved()),
        GateState::NotReached
    );
    let mut accepting = unheld.clone();
    let given = Facts {
        part: Some(held("view-32")),
        ..facts()
    };
    write(&mut accepting, &given, 32);
    assert_eq!(at_station(&accepting), "build");
    assert_eq!(
        gates::accepted(&accepting, &spec_approved()),
        Some(&accepted)
    );
    let assembly = accepting.assembly().unwrap();
    let specify = &assembly.cycles_in_order()[1];
    let how = &specify.end.as_ref().unwrap().how;
    assert_eq!(how, &Ending::Accepted(Box::new(accepted.clone())));
    assert_eq!(accepted.block, main.find(&handle("spec")).unwrap().key);
    let expected = Pin {
        act: specify.end.as_ref().unwrap().act.clone(),
        view: accepting.find(&handle("view-32")).unwrap().key,
        state_root: STATE_ROOT.to_owned(),
    };
    assert_eq!(assembly.pins, [expected]);
    assert_eq!(assembly.pins[0].act.at, at(32));
}

#[test]
fn a_sub_assembly_starts_at_specify_and_its_accepted_part_moves_its_stages_for_the_view_s_agent() {
    let mut main = main_planned();
    let sub = recorded_sub(&mut main);
    let starter = Some(main_agent());
    assert_eq!(stage_of(&sub, "order").0, Status::Done);
    assert_eq!(stage_of(&sub, "specify"), (Status::Active, starter));
    let accepted = parts::taken(&main, &sub).unwrap().accepted;
    let given = Facts {
        part: Some(HeldPart {
            view: handle("view-32"),
            accepted,
        }),
        ..facts()
    };
    let mut accepting = sub.clone();
    let batch = json!([view("view-32", "specify")]);
    try_write_given(&mut accepting, &batch, &context(&subagent(), 32), &given).unwrap();
    assert_eq!(at_station(&accepting), "build");
    assert_eq!(stage_of(&accepting, "specify").0, Status::Done);
    assert_eq!(
        stage_of(&accepting, "build"),
        (Status::Active, Some(subagent()))
    );
}

#[test]
fn a_sub_assembly_whose_start_its_main_s_task_does_not_record_takes_no_part() {
    let mut main = main_planned();
    // Its root names the task, as a start refused by the main's task would have left it.
    let unrecorded = started_sub(&main);
    let untasked = |main: &YardLog, sub: &YardLog| {
        let taken = parts::taken(main, sub);
        matches!(taken, Err(parts::Untaken::Untasked { .. }))
            && parts::named_for(main, sub).is_empty()
    };
    assert!(untasked(&main, &unrecorded), "the task records no start");
    let recorded = recorded_sub(&mut main);
    assert!(parts::taken(&main, &recorded).is_ok());
    assert!(!parts::named_for(&main, &recorded).is_empty());
    assert!(
        untasked(&main, &unrecorded),
        "the task records the start of another"
    );
}

#[test]
fn a_spec_diff_a_sub_assembly_sends_of_its_own_is_refused_saying_the_main_accepts_its_part() {
    let sub = started_sub(&main_planned());
    let spec = json!({"id": "spec", "kind": "approval", "stage": "specify", "title": "Spec",
                      "markdown": "Mine.", "gate": "spec-approved"});
    let found = refused_sent(&sub, &json!([view("view", "specify"), spec]));
    assert!(
        says(&found, "gate", "the main accepts the sub-assembly's part"),
        "{found:?}"
    );
}

/// The breach the end of the turn of `sub`'s main agent in `spec` makes, kept going once already
/// where `kept_going` says so, the tree's state root the latest view's where `at_root` says so.
fn turn_end(sub: &YardLog, at_root: bool, kept_going: bool) -> Option<Breach> {
    let part = SubPart::of(sub);
    let gate = Gate {
        checks_pass: Some(true),
        view_at_root: at_root,
        ..Gate::default()
    };
    let facts = Judged {
        gate,
        assembly: sub.assembly(),
        part: part.as_ref(),
        ..Judged::default()
    };
    judge(Mode::Spec, &Action::TurnEnd { kept_going }, facts)
}

/// The steps of `breach`, a turn kept going in `spec`, which never ask for an approval.
fn steps(breach: Option<Breach>) -> String {
    let breach = breach.expect("the turn is kept going");
    assert_eq!(breach.rule, Rule::TurnEndInSpec);
    let steps = breach.steps.join(" ");
    assert!(!steps.contains("approval"), "{steps}");
    steps
}

/// The criterion of the part the view [`viewed`] finds the tree lacking.
const LACKED: &str = "01a1646f-546d-7042-befd-ea4a4433bbd4";

/// Records the view `id` of `sub` at `seconds`, its report naming each of `differs`, a criterion
/// the tree lacks, by its key and name, as the view of a tree that does not hold its part does.
fn viewed(sub: &mut YardLog, id: &str, seconds: u64, differs: &[(&str, &str)]) {
    let differs: Vec<Value> = (differs.iter())
        .map(|(key, name)| json!({"key": key, "kind": "criterion", "name": name, "how": "lacking"}))
        .collect();
    let report = json!({"nodes": [], "part": {"holds": false, "differs": differs}});
    let inputs = inputs(&json!([view(id, "specify")]));
    let (recorded, _) = recorded();
    let reports = (inputs.iter())
        .map(|input| {
            (
                input.id.clone(),
                Ok((recorded.clone(), Datum::from(&report))),
            )
        })
        .collect();
    let context = context(&main_agent(), seconds);
    yardlog::write::write_with(sub, &inputs, &context, &reports, &facts()).unwrap();
}

#[test]
fn a_sub_assembly_s_turn_in_spec_is_kept_going_once_naming_the_view_to_record_and_no_approval() {
    let sub = recorded_sub(&mut main_planned());
    let said = steps(turn_end(&sub, false, false));
    assert!(said.contains("Record a `spec-change` view"), "{said}");
    assert_eq!(
        turn_end(&sub, false, true),
        None,
        "a second end of the turn"
    );
}

#[test]
fn where_a_sub_assembly_s_view_differs_from_its_part_the_steps_name_each_node_and_the_main() {
    let mut sub = recorded_sub(&mut main_planned());
    viewed(
        &mut sub,
        "view",
        30,
        &[(LACKED, "A book added twice appears once.")],
    );
    let said = steps(turn_end(&sub, true, false));
    assert!(
        said.contains("`A book added twice appears once.`"),
        "{said}"
    );
    assert!(said.contains(LACKED), "{said}");
    assert!(said.contains("the main's Specify"), "{said}");
}

#[test]
fn a_sub_assembly_s_turn_ends_once_it_sent_the_person_a_submission_after_its_latest_view() {
    let mut sub = recorded_sub(&mut main_planned());
    let asked = |id: &str| {
        let mut asked = question(id);
        asked["stage"] = json!("specify");
        json!([asked])
    };
    send(&mut sub, &asked("before"), 25);
    viewed(&mut sub, "view", 30, &[]);
    assert!(
        turn_end(&sub, true, false).is_some(),
        "asked before the view"
    );
    send(&mut sub, &asked("after"), 31);
    assert_eq!(turn_end(&sub, true, false), None, "while it is open");
    answer(&mut sub, "after", "A", &person(Channel::Page, 32));
    assert_eq!(turn_end(&sub, true, false), None, "once it is answered");
}

#[test]
fn a_sub_assembly_s_turn_ends_once_its_main_was_sent_back_after_its_latest_view() {
    let mut main = main_planned();
    let mut sub = recorded_sub(&mut main);
    viewed(&mut sub, "view", 30, &[]);
    assert!(turn_end(&sub, true, false).is_some());
    let held = MainHold {
        by: MainReturn {
            main: main.root.key,
            back: ReturnKey::mint(),
        },
        at: at(31),
        actor: Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned(),
        },
        channel: Some(Channel::Terminal),
        recorder: Some(main_agent()),
        reason: "The shelf holds more.".to_owned(),
    };
    hold(&mut sub, &held, &facts(), false).unwrap();
    assert_eq!(turn_end(&sub, true, false), None);
}

#[test]
fn a_sub_assembly_s_turn_ends_once_its_gate_spec_approved_passed_by_the_main_s_approval() {
    let mut main = main_planned();
    let mut sub = recorded_sub(&mut main);
    let given = Facts {
        part: Some(HeldPart {
            view: handle("view"),
            accepted: parts::taken(&main, &sub).unwrap().accepted,
        }),
        ..facts()
    };
    let batch = json!([view("view", "specify")]);
    try_write_given(&mut sub, &batch, &context(&main_agent(), 30), &given).unwrap();
    assert!(gates::passed(&sub, &spec_approved()));
    assert_eq!(turn_end(&sub, true, false), None);
}
