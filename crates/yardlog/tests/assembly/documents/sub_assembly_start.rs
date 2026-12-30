//! A sub-assembly started from its main Assembly's task: its root names the main, the main's stage
//! and the task as its parent; it takes the main's base branch, and the name and size the split
//! gives it; its intent is the main's agreed intent with the split's aims for it; its gate intent
//! agreed passes by the person's approval of the main's intent, its cycle at Order ending as
//! accepted in the main and the next starting at Specify, with nothing put to the person; and the
//! main's task records it, staying open. A main or a task it cannot start from is refused, naming
//! why, and an intent written for a sub-assembly is refused.

use serde_json::json;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::gates::{self, GateState};
use yardlog::log::Parent;
use yardlog::record::assembly::{Accepted, Ending};
use yardlog::record::body::{Body, Status, SubAssemblyLog, TaskState, Verdict};
use yardlog::record::intent::{Size, SizeSource, Sizing};
use yardlog::record::line::GateId;
use yardlog::write::start::Start;
use yardlog::write::sub_assembly::{self, Unsplit, from_main, record_started};
use yardlog::{Actor, Channel, YardLog};

use super::intent::held;
use super::parts::{DOOR, FITS, HOLD, HOLDS, OPENS, SHELF, main_at_build, main_at_specify, plan};
use super::parts::{report, worked};
use crate::assembly::refusals::{refused, says};
use crate::assembly::{decide, facts, read_back, send, write};
use crate::common::{at, context, handle, main_agent, opened};

/// The sub-assemblies' branch.
pub(crate) const SUB: &str = "feat/the-shelf";

/// A main Assembly at Build whose spec diff, split between the shelf and the door, the person
/// approved, its plan, with a task for each and one of its own, unapproved.
fn main_unplanned() -> YardLog {
    let change = report(
        &[
            (HOLD, Touch::Changed),
            (HOLDS, Touch::Changed),
            (FITS, Touch::Changed),
            (OPENS, Touch::Changed),
        ],
        &[],
    );
    let mut log = main_at_build(&change, &[(1, &[SHELF]), (2, &[DOOR])]);
    let tasks = [
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS]),
        worked("launch", None, &[SHELF]),
    ];
    send(&mut log, &plan(&tasks), 7);
    log
}

/// [`main_unplanned`], its plan approved.
pub(crate) fn main_planned() -> YardLog {
    let mut log = main_unplanned();
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    log
}

/// The start of the sub-assembly on [`SUB`] by the main agent at 20 seconds, naming a base and a
/// name of its own, which a sub-assembly does not take.
fn starting() -> Start {
    Start {
        branch: SUB.to_owned(),
        base: "feat/elsewhere".to_owned(),
        name: Some("Not the split's".to_owned()),
        at: at(20),
        agent: main_agent(),
        head: Some("c9".to_owned()),
    }
}

/// The sub-assembly of `main`'s task `shelf`, started.
pub(crate) fn started_sub(main: &YardLog) -> YardLog {
    let from = from_main(main, "shelf").unwrap();
    sub_assembly::start(&starting(), &from).unwrap().0
}

/// [`started_sub`], its start recorded in `main`'s task `shelf`, through which it takes its part.
pub(crate) fn recorded_sub(main: &mut YardLog) -> YardLog {
    let sub = started_sub(main);
    let task = main.find(&handle("shelf")).unwrap().key;
    record_started(main, task, (sub.root.key, SUB), (&main_agent(), at(21))).unwrap();
    sub
}

fn intent_agreed() -> GateId {
    GateId::parse("intent-agreed").unwrap()
}

fn status(log: &YardLog, id: &str) -> Status {
    match &log.find(&handle(id)).unwrap().current().body {
        Body::Stage(stage) => stage.status,
        other => panic!("not a stage: {other:?}"),
    }
}

#[test]
fn a_sub_assembly_s_root_names_the_main_its_stage_and_its_task_as_its_parent() {
    let main = main_planned();
    let sub = started_sub(&main);
    let task = main.find(&handle("shelf")).unwrap().key;
    let (stage, _) = main.block(task).unwrap();
    let expected = Parent {
        key: main.root.key,
        opened_by: stage.stage.key.stage(),
        task: Some(task),
    };
    assert_eq!(sub.root.parent, Some(expected));
    assert!(sub.is_sub_assembly() && !main.is_sub_assembly());
    assert_eq!(read_back(&sub), sub);
}

#[test]
fn a_sub_assembly_takes_the_main_s_base_branch_and_the_split_s_name_and_size() {
    let main = main_planned();
    let sub = started_sub(&main);
    assert_eq!(
        (sub.root.base.as_str(), main.root.base.as_str()),
        ("develop", "develop")
    );
    assert_eq!(sub.assembly().unwrap().name, "The shelf");
    let expected = Sizing {
        size: Size::Medium,
        source: SizeSource::Split,
        reach: None,
    };
    assert_eq!(held(&sub).size, Some(expected));
    let root = sub
        .files()
        .into_iter()
        .find(|(name, _)| name == "yardlog.yaml");
    assert!(root.is_some_and(|(_, text)| text.contains("base: \"develop\"")));
}

#[test]
fn a_sub_assembly_s_intent_is_the_main_s_agreed_intent_with_the_split_s_aims_and_no_split() {
    let main = main_planned();
    let sub = started_sub(&main);
    let agreed = held(&main);
    let intent = held(&sub);
    assert_eq!(intent.aims, agreed.aims[..1]);
    assert_eq!(
        (&intent.keeps, &intent.leaves_out),
        (&agreed.keeps, &agreed.leaves_out)
    );
    assert_eq!(intent.split, []);
    assert_eq!(agreed.split.len(), 2);
    let (_, version) = gates::intent(&sub).unwrap();
    let Body::Approval(approval) = &version.body else {
        panic!("the intent is an approval");
    };
    assert_eq!(approval.intent, intent);
    assert_eq!(approval.markdown, "Books lie on the floor.");
    let door = sub_assembly::start(&starting(), &from_main(&main, "door").unwrap())
        .unwrap()
        .0;
    assert_eq!(held(&door).aims, agreed.aims[1..]);
}

#[test]
fn its_gate_intent_agreed_passes_by_the_main_s_approval_naming_the_person_who_gave_it() {
    let main = main_planned();
    let sub = started_sub(&main);
    let (block, response) = gates::passing(&main, &intent_agreed()).unwrap();
    let expected = Accepted {
        main: main.root.key,
        block: block.key,
        approval: response.key,
        act: response.act.clone(),
        channel: Channel::Page,
    };
    assert_eq!(gates::accepted(&sub, &intent_agreed()), Some(&expected));
    assert_eq!(
        expected.act.actor,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned()
        }
    );
    assert_eq!(gates::state(&sub, &intent_agreed()), GateState::Passed);
    assert!(gates::passing(&sub, &intent_agreed()).is_none());
    assert_eq!(gates::accepted(&main, &intent_agreed()), None);
}

#[test]
fn its_cycle_at_order_ends_as_accepted_in_the_main_and_the_next_starts_at_specify() {
    let main = main_planned();
    let sub = started_sub(&main);
    let cycles = sub.assembly().unwrap().cycles_in_order();
    let stations: Vec<&str> = cycles.iter().map(|cycle| cycle.station.as_str()).collect();
    assert_eq!(stations, ["order", "specify"]);
    let end = cycles[0].end.as_ref().unwrap();
    assert!(matches!(&end.how, Ending::Accepted(accepted) if accepted.main == main.root.key));
    assert_eq!(end.act, cycles[1].act);
    assert_eq!(cycles[1].end, None);
    assert_eq!(sub.root.submissions, [], "nothing is put to the person");
    let intent = sub.find(&handle("intent")).unwrap();
    assert_eq!(intent.responses, []);
    assert_eq!(
        (status(&sub, "order"), status(&sub, "specify")),
        (Status::Done, Status::Active)
    );
    assert_eq!(status(&sub, "build"), Status::Planned);
    let files = sub.files();
    let root = &files
        .iter()
        .find(|(name, _)| name == "yardlog.yaml")
        .unwrap()
        .1;
    assert!(root.contains("how: accepted"), "{root}");
    assert_eq!(read_back(&sub), sub);
}

#[test]
fn the_main_s_task_records_the_sub_assembly_s_key_and_branch_and_stays_open() {
    let mut main = main_planned();
    let sub = started_sub(&main);
    let task = main.find(&handle("shelf")).unwrap().key;
    let revision = main.root.revision;
    let agent = main_agent();
    let written = record_started(&mut main, task, (sub.root.key, SUB), (&agent, at(21))).unwrap();
    assert_eq!(written, revision + 1);
    let Body::Task(held) = &main.find(&handle("shelf")).unwrap().current().body else {
        panic!("not a task");
    };
    assert_eq!(held.state, TaskState::Open);
    let started = held.sub_assembly.as_ref().unwrap();
    let expected = SubAssemblyLog {
        key: sub.root.key,
        branch: SUB.to_owned(),
    };
    assert_eq!(
        (started.number, started.started.as_ref()),
        (1, Some(&expected))
    );
    assert_eq!(read_back(&main), main);
    let again = record_started(&mut main, task, (sub.root.key, SUB), (&agent, at(22)));
    assert!(matches!(again, Err(Unsplit::Started { .. })), "{again:?}");
    let refused = from_main(&main, "shelf").unwrap_err();
    assert_eq!(
        refused.to_string(),
        format!("the task `shelf` names a sub-assembly that started already, on `{SUB}`")
    );
}

#[test]
fn a_start_whose_yard_log_was_not_saved_is_taken_back_from_the_main_s_task_alone() {
    let mut main = main_planned();
    let sub = started_sub(&main);
    let task = main.find(&handle("shelf")).unwrap().key;
    let agent = main_agent();
    record_started(&mut main, task, (sub.root.key, SUB), (&agent, at(21))).unwrap();
    let before = main.clone();
    let other = started_sub(&main_planned()).root.key;
    let release = sub_assembly::release_started;
    assert_eq!(release(&mut main, task, other, (&agent, at(22))), None);
    assert_eq!(
        main, before,
        "the start of another Yard Log is left as it is"
    );
    let revision = release(&mut main, task, sub.root.key, (&agent, at(22)));
    assert_eq!(revision, Some(before.root.revision + 1));
    let Body::Task(held) = &main.find(&handle("shelf")).unwrap().current().body else {
        panic!("not a task");
    };
    assert_eq!(held.state, TaskState::Open);
    let named = held.sub_assembly.as_ref().unwrap();
    assert_eq!((named.number, named.started.as_ref()), (1, None));
    assert_eq!(read_back(&main), main);
    // The task takes a start again.
    let again = from_main(&main, "shelf").unwrap();
    assert_eq!(again.task, handle("shelf"));
    record_started(&mut main, task, (other, SUB), (&agent, at(23))).unwrap();
}

#[test]
fn a_main_that_is_plain_a_sub_assembly_closed_or_not_at_build_with_its_plan_approved_is_refused() {
    let refusal = |log: &YardLog| from_main(log, "shelf").unwrap_err().to_string();
    assert!(refusal(&opened()).contains("`feat/x` is not an Assembly's"));
    let sub = started_sub(&main_planned());
    assert!(refusal(&sub).contains("a sub-assembly is not split again"));
    let at_specify = refusal(&main_at_specify());
    assert!(at_specify.contains("is at `specify`"), "{at_specify}");
    let unplanned = refusal(&main_unplanned());
    assert!(unplanned.contains("at `build`"), "{unplanned}");
    assert!(
        unplanned.contains("has not approved its plan"),
        "{unplanned}"
    );
    let mut closed = main_planned();
    closed.root.closed = Some(closed.root.opened.clone());
    assert!(refusal(&closed).contains("is closed"));
}

#[test]
fn a_task_that_is_not_open_names_no_sub_assembly_or_is_none_is_refused_naming_it() {
    let mut main = main_planned();
    let refusal = |log: &YardLog, task: &str| from_main(log, task).unwrap_err().to_string();
    assert!(refusal(&main, "launch").contains("the task `launch` names no sub-assembly"));
    assert!(refusal(&main, "plan").contains("holds no task `plan`"));
    assert!(refusal(&main, "lamp").contains("holds no task `lamp`"));
    let door = main.find(&handle("door")).unwrap().key;
    assert!(
        from_main(&main, &door.to_string()).is_ok(),
        "a task is named by its key too"
    );
    let mut active = worked("door", Some(2), &[]);
    active["state"] = json!("active");
    write(&mut main, &json!([active]), &context(&main_agent(), 9));
    assert_eq!(
        refusal(&main, "door"),
        "the task `door` is `active`: a sub-assembly starts for an open task"
    );
}

#[test]
fn an_intent_written_for_a_sub_assembly_is_refused_saying_the_main_s_is_its_own() {
    let sub = started_sub(&main_planned());
    for id in ["intent", "again"] {
        let batch = json!([{"id": id, "kind": "approval", "stage": "order", "title": "I",
                            "markdown": "Mine.", "gate": "intent-agreed"}]);
        let found = refused(&sub, &batch);
        assert!(
            says(
                &found,
                "gate",
                "the main Assembly's intent is the sub-assembly's"
            ),
            "{found:?}"
        );
    }
    let rewrite = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "I",
                          "markdown": "Mine."}]);
    let found = refused(&sub, &rewrite);
    assert!(
        says(
            &found,
            "gate",
            "the main Assembly's intent is the sub-assembly's"
        ),
        "{found:?}"
    );
}
