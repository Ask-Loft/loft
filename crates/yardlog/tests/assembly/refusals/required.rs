//! What a block of an Assembly is refused without: the gate a station's approval or plan serves
//! and its text, the spec nodes a task of Build serves and an agent's decision bears on, and why
//! a task was dropped. A block written again keeps what it held, a task mirrored from an agent's
//! own list is asked for neither nodes nor reason, and a plain Yard Log is held to none of it.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::gates::{GateState, state};
use yardlog::record::body::{Body, Task, TaskType, Verdict};
use yardlog::record::line::GateId;
use yardlog::write::{Facts, write_with};

use super::{refused, says};
use crate::assembly::cycles::planned;
use crate::assembly::{
    NODE, decide, facts, faults, gated, move_to, pass, send, started, view, write,
};
use crate::common::{context, handle, inputs, main_agent};

/// The block `id` of `kind` at `stage`, with `markdown` and no gate.
fn gateless(id: &str, kind: &str, stage: &str, markdown: &str) -> Value {
    json!({"id": id, "kind": kind, "stage": stage, "title": id, "markdown": markdown})
}

fn task(log: &YardLog, id: &str) -> Task {
    match &log.find(&handle(id)).unwrap().current().body {
        Body::Task(task) => task.clone(),
        other => panic!("not a task: {other:?}"),
    }
}

#[test]
fn an_approval_or_a_plan_of_a_station_that_keeps_a_gate_for_it_is_refused_without_the_gate() {
    for (kind, stage, gate) in [
        ("approval", "order", "`intent-agreed`"),
        ("approval", "specify", "`spec-approved`"),
        ("plan", "build", "`plan-approved`"),
        ("approval", "ship", "`ship-approved`"),
    ] {
        let found = refused(&started(), &json!([gateless("a", kind, stage, "Text.")]));
        assert!(says(&found, "gate", "is required"), "{kind}: {found:?}");
        assert!(says(&found, "gate", gate), "{kind}: {found:?}");
    }
}

#[test]
fn a_block_the_station_keeps_no_gate_for_is_written_without_one() {
    let mut log = planned();
    write(
        &mut log,
        &json!([
            gateless("aside", "approval", "build", "Also this?"),
            gateless("summary", "approval", "qa", "Every check passes."),
            gateless("outline", "plan", "specify", "First the Feature.")
        ]),
        &context(&main_agent(), 9),
    );
}

#[test]
fn a_block_that_serves_a_gate_with_blank_text_is_refused() {
    for (stage, gate) in [
        ("order", "intent-agreed"),
        ("specify", "spec-approved"),
        ("build", "plan-approved"),
        ("ship", "ship-approved"),
    ] {
        for blank in ["", " \n\t"] {
            let mut block = gated("a", stage, gate, blank);
            // A spec diff holds words until an intent whose aims it answers is agreed.
            block["markdown"] = json!(blank);
            block.as_object_mut().unwrap().remove("answers");
            let found = refused(&started(), &json!([block]));
            assert!(says(&found, "markdown", "is blank"), "{gate}: {found:?}");
            assert!(says(&found, "markdown", gate), "{gate}: {found:?}");
        }
    }
}

#[test]
fn a_block_written_again_without_its_gate_still_serves_it_and_may_not_go_blank() {
    let mut log = started();
    let intent = gated("intent", "order", "intent-agreed", "A shelf.");
    write(&mut log, &json!([intent]), &context(&main_agent(), 1));
    let blank = refused(&log, &json!([gateless("intent", "approval", "order", " ")]));
    assert!(says(&blank, "markdown", "is blank"), "{blank:?}");
    let revised = json!([gateless("intent", "approval", "order", "A taller shelf.")]);
    send(&mut log, &revised, 2);
    decide(&mut log, "intent", Verdict::Approved, 3, &facts());
    let gate = GateId::parse("intent-agreed").unwrap();
    assert_eq!(state(&log, &gate), GateState::Passed);
}

#[test]
fn a_new_task_of_build_is_refused_without_the_spec_nodes_it_serves() {
    let bare =
        |stage: &str| json!([{"id": "t", "kind": "task", "stage": stage, "title": "Cut the wood"}]);
    let found = refused(&started(), &bare("build"));
    assert!(says(&found, "serves", "is required"), "{found:?}");
    for stage in ["order", "specify", "qa", "ship"] {
        write(&mut started(), &bare(stage), &context(&main_agent(), 1));
    }
}

/// The task `t` of the type `kind` at `stage`, serving `serves`.
fn typed(kind: &str, stage: &str, serves: &[&str]) -> Value {
    json!([{"id": "t", "kind": "task", "stage": stage, "title": "Read the change", "type": kind,
            "serves": serves}])
}

#[test]
fn a_review_needs_no_spec_node_at_any_station_while_a_fix_of_build_does() {
    for stage in ["order", "specify", "build", "qa", "ship"] {
        let mut log = started();
        write(
            &mut log,
            &typed("review", stage, &[]),
            &context(&main_agent(), 1),
        );
        assert!(task(&log, "t").serves.is_empty(), "{stage}");
    }
    let found = refused(&started(), &typed("fix", "build", &[]));
    assert!(says(&found, "serves", "is required"), "{found:?}");
}

#[test]
fn a_review_of_build_with_no_spec_node_is_refused_another_type_until_it_names_one() {
    let mut log = started();
    write(
        &mut log,
        &typed("review", "build", &[]),
        &context(&main_agent(), 1),
    );
    for kind in ["regular", "fix"] {
        let found = refused(&log, &typed(kind, "build", &[]));
        assert!(says(&found, "serves", "is required"), "{kind}: {found:?}");
    }
    write(
        &mut log,
        &typed("regular", "build", &[NODE]),
        &context(&main_agent(), 2),
    );
}

#[test]
fn a_review_of_build_written_again_without_its_type_stays_a_review_mirrored_or_not() {
    let mut log = started();
    write(
        &mut log,
        &typed("review", "build", &[]),
        &context(&main_agent(), 1),
    );
    for (at, mirrored) in [(2, false), (3, true)] {
        let again = json!([{"id": "t", "kind": "task", "stage": "build", "title": "Read it all",
                            "state": "done"}]);
        let facts = Facts {
            mirrored,
            ..facts()
        };
        let wrote = context(&main_agent(), at);
        write_with(&mut log, &inputs(&again), &wrote, &[].into(), &facts).unwrap();
        assert_eq!(task(&log, "t").kind, TaskType::Review, "{mirrored}");
    }
}

#[test]
fn a_review_with_a_spec_node_or_of_another_station_takes_another_type() {
    for (stage, nodes) in [("build", &[NODE][..]), ("qa", &[])] {
        let mut log = started();
        write(
            &mut log,
            &typed("review", stage, nodes),
            &context(&main_agent(), 1),
        );
        write(
            &mut log,
            &typed("regular", stage, &[]),
            &context(&main_agent(), 2),
        );
    }
}

#[test]
fn a_task_of_build_written_again_may_leave_out_the_spec_nodes_which_it_keeps() {
    let mut log = planned();
    let again = json!([{"id": "work", "kind": "task", "stage": "build", "title": "Build the shelf",
                        "state": "active"}]);
    write(&mut log, &again, &context(&main_agent(), 9));
    assert_eq!(task(&log, "work").serves.len(), 1);
}

/// A decision `id` at `stage`, taken by `by` and bearing on `nodes`.
fn decision(id: &str, stage: &str, by: &str, nodes: &[&str]) -> Value {
    json!({"id": id, "kind": "decision", "stage": stage, "title": "Use oak",
           "consequence": "It lasts.", "takenBy": by, "bearsOn": nodes})
}

#[test]
fn a_decision_the_agent_takes_past_order_is_refused_without_the_spec_nodes_it_bears_on() {
    for stage in ["specify", "build", "qa", "ship"] {
        let found = refused(&started(), &json!([decision("d", stage, "agent", &[])]));
        assert!(says(&found, "bearsOn", "is required"), "{stage}: {found:?}");
        write(
            &mut started(),
            &json!([
                decision("named", stage, "agent", &[NODE]),
                decision("theirs", stage, "person", &[])
            ]),
            &context(&main_agent(), 1),
        );
    }
    let at_order = json!([decision("d", "order", "agent", &[])]);
    write(&mut started(), &at_order, &context(&main_agent(), 1));
}

#[test]
fn a_decision_written_again_may_leave_out_the_nodes_it_bears_on_which_it_keeps() {
    let mut log = started();
    for (nodes, seconds) in [(&[NODE][..], 1), (&[], 2)] {
        let batch = json!([decision("d", "build", "agent", nodes)]);
        write(&mut log, &batch, &context(&main_agent(), seconds));
    }
    let Body::Decision(held) = &log.find(&handle("d")).unwrap().current().body else {
        panic!("not a decision");
    };
    assert_eq!(held.bears_on.len(), 1);
}

/// The task `work` of Build in `state`, with `reason` where one is given.
fn work(state: &str, reason: Option<&str>) -> Value {
    let mut task = crate::assembly::work(state);
    if let Some(reason) = reason {
        task["reason"] = json!(reason);
    }
    json!([task])
}

#[test]
fn a_task_of_an_assembly_is_dropped_with_its_reason_which_goes_once_it_is_taken_up_again() {
    let mut log = planned();
    let found = refused(&log, &work("dropped", None));
    assert!(says(&found, "reason", "is required"), "{found:?}");
    let reason = |log: &YardLog| task(log, "work").reason;
    for (batch, kept) in [
        (work("dropped", Some("Bought one.")), Some("Bought one.")),
        (work("dropped", None), Some("Bought one.")),
        (work("open", None), None),
    ] {
        write(&mut log, &batch, &context(&main_agent(), 9));
        assert_eq!(reason(&log).as_deref(), kept);
    }
}

#[test]
fn a_reason_given_for_a_task_that_is_not_dropped_is_refused_naming_its_state() {
    for state in ["open", "active", "done"] {
        let found = refused(&planned(), &work(state, Some("Bought one.")));
        assert!(
            says(&found, "reason", &format!("`{state}`")),
            "{state}: {found:?}"
        );
    }
}

#[test]
fn a_task_mirrored_from_an_agent_s_own_list_needs_neither_spec_nodes_nor_a_reason() {
    let mirrored = Facts {
        mirrored: true,
        ..facts()
    };
    let mut log = planned();
    for state in ["active", "dropped"] {
        let batch = json!([{"id": "own", "kind": "task", "stage": "build", "title": "Own step",
                            "state": state}]);
        let (inputs, context) = (inputs(&batch), context(&main_agent(), 9));
        write_with(&mut log, &inputs, &context, &[].into(), &mirrored).unwrap();
    }
    assert_eq!(task(&log, "own").reason, None);
    let reasoned = json!([{"id": "own", "kind": "task", "stage": "build", "title": "Own step",
                           "state": "done", "reason": "No."}]);
    let refusal = write_with(
        &mut log,
        &inputs(&reasoned),
        &context(&main_agent(), 10),
        &[].into(),
        &mirrored,
    )
    .unwrap_err();
    assert!(says(&faults(&refusal), "reason", "`done`"), "{refusal:?}");
}

#[test]
fn a_plain_yard_log_asks_for_no_gate_text_nodes_or_reason() {
    let mut log = crate::common::planned();
    crate::common::write(
        &mut log,
        &json!([
            gateless("a", "approval", "design", ""),
            gateless("p", "plan", "design", ""),
            {"id": "d", "kind": "decision", "stage": "design", "title": "D", "consequence": "C"},
            {"id": "t", "kind": "task", "stage": "design", "title": "T", "state": "dropped"}
        ]),
        &context(&main_agent(), 5),
    );
}

#[test]
fn the_plan_is_refused_where_build_holds_no_open_task_to_carry_it_out() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    send(
        &mut log,
        &json!([
            view("spec-view", "specify"),
            gated("spec", "specify", "spec-approved", "The diff.")
        ]),
        4,
    );
    decide(&mut log, "spec", Verdict::Approved, 5, &facts());
    let plan = gated("plan", "build", "plan-approved", "1. Build.");
    let sending = yardlog::write::Context {
        send: true,
        ..context(&main_agent(), 6)
    };
    for tasks in [
        vec![],
        vec![crate::assembly::work("done")],
        vec![json!({"id": "t", "kind": "task", "stage": "qa", "title": "Look at it"})],
    ] {
        let batch = Value::Array([vec![plan.clone()], tasks].concat());
        let mut written = log.clone();
        let refusal = crate::assembly::try_write(&mut written, &batch, &sending).unwrap_err();
        assert_eq!(written, log);
        assert!(says(&faults(&refusal), "gate", "`serves`"), "{refusal:?}");
    }
    // A draft of the plan waits for its tasks: only sending it asks for them.
    write(&mut log, &json!([plan]), &context(&main_agent(), 6));
    let with_its_task = json!([plan, crate::assembly::work("open")]);
    write(&mut log, &with_its_task, &sending);
}
