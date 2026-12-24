//! An Assembly's tasks: each agent works through them one at a time, so making a task active
//! while another task of the same agent is active is refused, naming that task; a subagent and
//! its main agent each work their own. A change of one task is held to the rules of a batch.
//! Each version of a task records the cycle under way, and a cycle of Build that starts writes
//! again, as they stand, Build's tasks left to do.

use serde_json::{Value, json};
use yardlog::assembly::standing::placement::place;
use yardlog::input::read_batch;
use yardlog::log::Version;
use yardlog::query::executions;
use yardlog::record::body::{Body, Task, TaskState, Verdict};
use yardlog::record::keys::{CycleKey, Key, VersionKey};
use yardlog::write::Refusal;
use yardlog::write::back::back;
use yardlog::write::task_change::{TaskChange, TaskPatch, change_task};
use yardlog::{Agent, YardLog};

use super::cycles::planned as assembled;
use super::{
    NODE, asked, decide, facts, faults, gated, move_to, read_back, send, started, try_write, view,
    write,
};
use crate::common::{at, context, handle, main_agent, planned, subagent};

/// The task `id` at Intent in the state `state`.
fn task(id: &str, state: &str) -> Value {
    json!({"id": id, "kind": "task", "stage": "order", "title": id, "state": state})
}

/// [`task`], assigned to the subagent.
fn assigned(id: &str, state: &str) -> Value {
    let who = subagent();
    let sub = who.subagent.unwrap();
    let mut task = task(id, state);
    task["assignee"] = json!({
        "host": who.host, "session": who.session, "agent": sub.id, "agentType": sub.kind
    });
    task
}

#[test]
fn an_agent_making_a_second_task_active_is_refused_naming_its_active_task() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&main_agent(), 5),
    );
    let revision = log.root.revision;
    let refusal = try_write(
        &mut log,
        &json!([task("t2", "active")]),
        &context(&main_agent(), 6),
    )
    .unwrap_err();
    let faults = faults(&refusal);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].0, "state");
    assert!(faults[0].1.contains("`t1`"), "{}", faults[0].1);
    assert_eq!(log.root.revision, revision, "nothing is written");
}

#[test]
fn two_tasks_made_active_for_one_agent_in_one_batch_are_refused() {
    let mut log = started();
    let batch = json!([task("t1", "active"), task("t2", "active")]);
    let refusal = try_write(&mut log, &batch, &context(&main_agent(), 5)).unwrap_err();
    assert!(
        faults(&refusal)
            .iter()
            .any(|(field, message)| field == "state" && message.contains("`t1`")),
        "{refusal:?}"
    );
}

#[test]
fn a_task_made_done_in_the_same_batch_frees_its_agent_for_the_next() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&main_agent(), 5),
    );
    let batch = json!([task("t1", "done"), task("t2", "active")]);
    write(&mut log, &batch, &context(&main_agent(), 6));
}

#[test]
fn a_subagent_s_active_task_holds_back_neither_its_main_agent_nor_the_main_agent_s_a_subagent() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&subagent(), 5),
    );
    write(
        &mut log,
        &json!([task("t2", "active")]),
        &context(&main_agent(), 6),
    );
    let refusal = try_write(
        &mut log,
        &json!([task("t3", "active")]),
        &context(&subagent(), 7),
    )
    .unwrap_err();
    assert!(
        faults(&refusal)
            .iter()
            .any(|(_, message)| message.contains("`t1`")),
        "the subagent's own task holds it back: {refusal:?}"
    );
    let batch = json!([task("t1", "done"), task("t3", "active")]);
    write(&mut log, &batch, &context(&subagent(), 8));
}

#[test]
fn an_active_task_with_no_assignee_stays_the_work_of_the_agent_that_made_it_active() {
    let mut log = started();
    let write_by = |log: &mut YardLog, agent: &Agent, batch: &[Value], seconds| {
        write(log, &json!(batch), &context(agent, seconds));
    };
    write_by(&mut log, &subagent(), &[task("t1", "active")], 5);
    // The main agent writes the subagent's task again as it takes up one of its own.
    let batch = [task("t1", "active"), task("t2", "active")];
    write_by(&mut log, &main_agent(), &batch, 6);
    let works = |log: &YardLog, agent: &Agent| place(log, agent, None).unwrap().task;
    let key = |log: &YardLog, id: &str| Some(log.find(&handle(id)).unwrap().key.to_string());
    assert_eq!(works(&log, &subagent()), key(&log, "t1"));
    assert_eq!(works(&log, &main_agent()), key(&log, "t2"));
    let third = json!([task("t3", "active")]);
    let refusal = try_write(&mut log, &third, &context(&subagent(), 7)).unwrap_err();
    assert!(faults(&refusal)[0].1.contains("`t1`"), "{refusal:?}");
    write_by(&mut log, &main_agent(), &[task("t2", "done")], 8);
    write_by(&mut log, &main_agent(), &[task("t3", "active")], 9);
}

#[test]
fn a_task_assigned_to_a_subagent_is_the_subagent_s_to_work() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&main_agent(), 5),
    );
    let delegated = json!([assigned("t2", "active")]);
    write(&mut log, &delegated, &context(&main_agent(), 6));
}

#[test]
fn a_request_lies_in_the_task_it_names_though_done_and_in_its_agent_s_active_one_where_it_names_none()
 {
    let mut log = started();
    let batch = json!([assigned("read", "done"), assigned("next", "active")]);
    write(&mut log, &batch, &context(&main_agent(), 5));
    let lies = |named: Option<&str>| place(&log, &subagent(), named).unwrap().task;
    let key = |id: &str| Some(log.find(&handle(id)).unwrap().key.to_string());
    assert_eq!(lies(Some("read")), key("read"));
    assert_eq!(lies(None), key("next"));
    let theirs = place(&log, &main_agent(), Some("read"));
    assert_eq!(theirs, None, "another agent's task gives it no place");
}

/// Changes the plan's task `work` by `patch`, with the facts a write to the Assembly is given.
fn change(log: &mut YardLog, patch: &TaskPatch, seconds: u64) -> Result<TaskChange, Refusal> {
    change_task(
        log,
        &handle("work"),
        patch,
        &context(&main_agent(), seconds),
        &facts(),
    )
}

fn work(log: &YardLog) -> Task {
    match &log.find(&handle("work")).unwrap().current().body {
        Body::Task(task) => task.clone(),
        other => panic!("not a task: {other:?}"),
    }
}

#[test]
fn a_task_made_done_by_a_change_of_the_task_records_the_branch_s_head_as_a_batch_does() {
    let mut log = assembled();
    let done = TaskPatch {
        state: Some(TaskState::Done),
        ..TaskPatch::default()
    };
    change(&mut log, &done, 9).unwrap();
    assert_eq!(work(&log).commit.as_deref(), Some("c1"));
}

#[test]
fn a_change_that_drops_a_task_of_an_assembly_is_refused_without_its_reason() {
    let mut log = assembled();
    let before = log.clone();
    let mut dropped = TaskPatch {
        state: Some(TaskState::Dropped),
        ..TaskPatch::default()
    };
    let refusal = change(&mut log, &dropped, 9).unwrap_err();
    assert_eq!(faults(&refusal)[0].0, "reason", "{refusal:?}");
    assert_eq!(log, before);
    dropped.reason = Some("Bought one.".to_owned());
    change(&mut log, &dropped, 9).unwrap();
    assert_eq!(work(&log).reason.as_deref(), Some("Bought one."));
}

#[test]
fn a_task_of_the_plan_dropped_from_the_agent_s_own_list_stays_as_it_was() {
    let mut log = assembled();
    let before = log.clone();
    let dropped = TaskPatch {
        state: Some(TaskState::Dropped),
        mirror: true,
        ..TaskPatch::default()
    };
    let change = change(&mut log, &dropped, 9).unwrap();
    assert!(matches!(change, TaskChange::Unchanged), "{change:?}");
    assert_eq!(log, before);
}

/// The key of the cycle under way.
fn under_way(log: &YardLog) -> CycleKey {
    log.assembly().unwrap().current().unwrap().key
}

/// Every version of the block `id`, oldest first.
fn versions<'a>(log: &'a YardLog, id: &str) -> &'a [Version] {
    &log.find(&handle(id)).unwrap().versions
}

/// The person sends the Assembly back to `to` at `seconds`, asking in the chat.
fn sent_back(log: &mut YardLog, to: &str, seconds: u64) {
    back(log, &asked(to, "Fix the failing tests.", seconds), &facts()).unwrap();
}

/// The task `id` of Build in the state `state`.
fn build_task(id: &str, state: &str) -> Value {
    json!({"id": id, "kind": "task", "stage": "build", "title": id, "state": state,
           "serves": [NODE]})
}

/// Build's tasks `open`, `active`, made active by a subagent, and `dropped`, beside the plan's
/// `work`, made done, written at `seconds`; then the person sends the Assembly back to Specify.
fn more_work_then_specify(log: &mut YardLog, seconds: u64) {
    let mut dropped = build_task("dropped", "dropped");
    dropped["reason"] = json!("Not needed.");
    let batch = json!([
        build_task("open", "open"),
        dropped,
        build_task("work", "done")
    ]);
    write(log, &batch, &context(&main_agent(), seconds));
    let active = json!([build_task("active", "active")]);
    write(log, &active, &context(&subagent(), seconds + 1));
    sent_back(log, "specify", seconds + 2);
}

/// How many versions each of `ids` has.
fn counts(log: &YardLog, ids: &[&str]) -> Vec<usize> {
    ids.iter().map(|id| versions(log, id).len()).collect()
}

#[test]
fn each_version_of_a_task_records_the_cycle_under_way_whichever_command_or_adapter_writes_it() {
    let mut log = assembled();
    let cycle = under_way(&log);
    assert!(
        versions(&log, "work")
            .iter()
            .all(|version| version.cycle == Some(cycle)),
        "written by a batch"
    );
    let active = TaskPatch {
        state: Some(TaskState::Active),
        ..TaskPatch::default()
    };
    change(&mut log, &active, 9).unwrap();
    let last = |log: &YardLog| versions(log, "work").last().unwrap().cycle;
    assert_eq!(last(&log), Some(cycle), "changed by `loft yard task`");
    let mirrored = TaskPatch {
        state: Some(TaskState::Done),
        mirror: true,
        ..TaskPatch::default()
    };
    change(&mut log, &mirrored, 10).unwrap();
    assert_eq!(
        last(&log),
        Some(cycle),
        "mirrored from the agent's own list"
    );
    assert_eq!(read_back(&log), log, "and read back from its files");
}

#[test]
fn a_version_of_a_task_of_a_plain_yard_log_records_no_cycle() {
    let mut log = planned();
    let batch = json!([{"id": "t1", "kind": "task", "stage": "design", "title": "t1",
                        "state": "open"}]);
    write(&mut log, &batch, &context(&main_agent(), 5));
    assert_eq!(versions(&log, "t1")[0].cycle, None);
}

#[test]
fn a_task_written_with_a_cycle_of_its_own_is_refused_naming_the_field() {
    let log = assembled();
    for field in ["cycle", "repeats"] {
        let mut own = build_task("own", "open");
        own[field] = json!(under_way(&log).to_string());
        let faults = read_batch(&json!([own])).unwrap_err();
        let named = |fault: &yardlog::input::Fault| fault.block == "own" && fault.field == field;
        assert!(faults.iter().any(named), "{faults:?}");
    }
}

/// The person approves the spec diff again at `seconds`, sent with a new view of the change.
fn approve_spec_again(log: &mut YardLog, seconds: u64) {
    let batch = json!([
        view("spec-view-again", "specify"),
        gated("spec-approved", "specify", "spec-approved", "Agreed again.")
    ]);
    send(log, &batch, seconds);
    decide(
        log,
        "spec-approved",
        Verdict::Approved,
        seconds + 1,
        &facts(),
    );
}

/// The two ways a cycle of Build starts with tasks of Build left to do: spec approved again after
/// the person sent the Assembly back from Build to Specify, and a return from QA once a task was
/// written into Build's stage there. Each gives the Yard Log and the tasks left to do.
fn new_cycles_of_build() -> [(&'static str, YardLog, Vec<&'static str>); 2] {
    let mut again = assembled();
    more_work_then_specify(&mut again, 8);
    approve_spec_again(&mut again, 22);
    let mut returned = assembled();
    move_to(&mut returned, "build", "qa", 9);
    let late = json!([build_task("late", "open")]);
    write(&mut returned, &late, &context(&main_agent(), 10));
    sent_back(&mut returned, "build", 20);
    [
        ("spec approved again", again, vec!["open", "active"]),
        ("a return from QA", returned, vec!["late"]),
    ]
}

#[test]
fn a_task_open_or_active_when_a_cycle_of_build_starts_gets_a_new_version_recording_that_cycle_its_body_unchanged()
 {
    for (by, log, left) in new_cycles_of_build() {
        let current = log.assembly().unwrap().current().unwrap();
        assert_eq!(current.station.as_str(), "build", "{by}");
        for id in left {
            let [.., before, last] = versions(&log, id) else {
                panic!("{by}, {id}: written again")
            };
            assert_eq!(last.cycle, Some(current.key), "{by}, {id}");
            assert_eq!(last.body, before.body, "{by}, {id}: as it stands");
            assert_eq!(
                last.act, current.act,
                "{by}, {id}: by the Act that started it"
            );
        }
        assert_eq!(read_back(&log), log, "{by}: read back from its files");
    }
}

#[test]
fn a_task_done_or_dropped_when_a_cycle_of_build_starts_gets_no_new_version() {
    let mut log = assembled();
    more_work_then_specify(&mut log, 8);
    let before = counts(&log, &["work", "dropped"]);
    approve_spec_again(&mut log, 22);
    let current = log.assembly().unwrap().current().unwrap();
    assert_eq!(
        current.station.as_str(),
        "build",
        "a cycle of Build started"
    );
    assert_eq!(counts(&log, &["work", "dropped"]), before);
}

#[test]
fn a_cycle_that_starts_at_another_station_writes_no_task_again() {
    let mut log = assembled();
    let batch = json!([build_task("open", "open")]);
    write(&mut log, &batch, &context(&main_agent(), 8));
    let before = counts(&log, &["open", "work"]);
    sent_back(&mut log, "specify", 20);
    assert_eq!(counts(&log, &["open", "work"]), before);
}

#[test]
fn a_cycle_of_build_that_a_stage_made_active_starts_writes_build_s_tasks_left_to_do_again_too() {
    let mut log = assembled();
    more_work_then_specify(&mut log, 8);
    // On a line where no gate ends Specify, a stage of Build made active moves the Assembly on.
    let line = &mut log.root.assembly.as_deref_mut().unwrap().line;
    let specify = line
        .stations
        .iter_mut()
        .find(|station| station.id.as_str() == "specify");
    specify.unwrap().gate = None;
    move_to(&mut log, "specify", "build", 22);
    let current = log.assembly().unwrap().current().unwrap();
    assert_eq!(
        current.station.as_str(),
        "build",
        "a cycle of Build started"
    );
    for id in ["open", "active"] {
        assert_eq!(
            versions(&log, id).last().unwrap().cycle,
            Some(current.key),
            "{id}"
        );
    }
}

#[test]
fn the_version_written_again_is_the_task_s_latest_though_a_version_before_it_carries_a_later_time()
{
    // A version of `open` written at 40, as a machine whose clock runs ahead can leave one, later
    // than the approval at 23 that starts Build's cycle, by a key of now and by one of later still.
    let ahead = Key::parse("7fffffff-ffff-7000-8000-000000000000").unwrap();
    for key in [VersionKey::mint(), VersionKey::new(ahead)] {
        let mut log = assembled();
        more_work_then_specify(&mut log, 8);
        let id = handle("open");
        let mut blocks = log.stages.iter_mut().flat_map(|file| &mut file.blocks);
        let block = blocks.find(|block| block.id == id).unwrap();
        let mut later = block.current().clone();
        later.key = key;
        later.act.at = at(40);
        block.versions.push(later);
        approve_spec_again(&mut log, 22);
        let current = log.assembly().unwrap().current().unwrap();
        assert_eq!(current.station.as_str(), "build", "a cycle started there");
        let (cycle, act) = (current.key, current.act.clone());
        let open = log.find(&id).unwrap();
        let again = open.current();
        assert_eq!(again.cycle, Some(cycle), "{:?}", open.versions);
        assert_eq!(again.act, act, "the Act that started the cycle");
        assert_eq!(read_back(&log), log, "read back from its files");
    }
}

#[test]
fn an_active_task_written_again_goes_on_with_the_execution_it_had() {
    let [(_, log, _), _] = new_cycles_of_build();
    let runs = executions(log.find(&handle("active")).unwrap());
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].ended, None);
}

#[test]
fn a_plain_yard_log_keeps_more_than_one_task_active_for_an_agent() {
    let mut log = planned();
    let batch = json!([
        {"id": "t1", "kind": "task", "stage": "design", "title": "t1", "state": "active"},
        {"id": "t2", "kind": "task", "stage": "design", "title": "t2", "state": "active"}
    ]);
    write(&mut log, &batch, &context(&main_agent(), 5));
}
