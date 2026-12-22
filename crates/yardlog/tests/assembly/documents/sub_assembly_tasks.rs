//! The tasks of a main Assembly's Build that its sub-assemblies work: each names in
//! `subAssembly` a sub-assembly of the split that no other task names, and serves each node of
//! its part; the plan holds one for each sub-assembly. Each refusal changes nothing.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::answered::Touch;
use yardlog::input::read_batch;
use yardlog::record::body::{Body, SubAssembly, SubAssemblyLog, Task, Verdict};
use yardlog::record::keys::YardLogKey;

use super::parts::{DOOR, FITS, HOLD, HOLDS, OPENS, SHELF, main_at_build, plan, report, worked};
use crate::assembly::refusals::{refused, refused_sent, says};
use crate::assembly::{decide, facts, read_back, send, started, write};
use crate::common::{context, handle, main_agent, opened};

/// A main Assembly at Build whose approved spec diff changes the shelf's Requirement and both its
/// criteria, the shelf's part, and the door's criterion, the door's part.
fn building() -> YardLog {
    let change = report(
        &[
            (HOLD, Touch::Changed),
            (HOLDS, Touch::Changed),
            (FITS, Touch::Changed),
            (OPENS, Touch::Changed),
        ],
        &[],
    );
    main_at_build(&change, &[(1, &[SHELF]), (2, &[DOOR])])
}

fn task(log: &YardLog, id: &str) -> Task {
    match &log.find(&handle(id)).unwrap().current().body {
        Body::Task(task) => task.clone(),
        other => panic!("not a task: {other:?}"),
    }
}

/// The faults of `batch` written to `log` at 10 seconds, after its tasks were last written, which
/// is left as it was.
fn refused_later(log: &YardLog, batch: &Value) -> Vec<(String, String)> {
    let mut written = log.clone();
    let context = context(&main_agent(), 10);
    let refusal = crate::assembly::try_write(&mut written, batch, &context).unwrap_err();
    assert_eq!(&written, log, "a refused batch changed Yard Log");
    crate::assembly::faults(&refusal)
}

/// The sub-assembly `number`, which has not started.
const fn worked_by(number: u32) -> SubAssembly {
    SubAssembly {
        number,
        started: None,
    }
}

#[test]
fn a_task_names_the_sub_assembly_that_works_it_and_once_it_has_started_its_key_and_branch() {
    let mut log = building();
    let tasks = [
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS]),
    ];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    assert_eq!(task(&log, "shelf").sub_assembly, Some(worked_by(1)));
    let mut again = worked("shelf", None, &[]);
    again["state"] = json!("active");
    write(&mut log, &json!([again]), &context(&main_agent(), 9));
    let kept = task(&log, "shelf").sub_assembly;
    assert_eq!(kept, Some(worked_by(1)), "kept");
    assert_eq!(read_back(&log), log);
    // Yard Client records where a started sub-assembly runs; a rewrite of the task keeps it.
    let started = SubAssemblyLog {
        key: YardLogKey::mint(),
        branch: "feat/shelf-part".to_owned(),
    };
    let block = log.find(&handle("shelf")).unwrap().key;
    let (file, place) = (log.stages.iter_mut().enumerate())
        .find_map(|(at, file)| Some((at, file.blocks.iter().position(|b| b.key == block)?)))
        .unwrap();
    let version = log.stages[file].blocks[place].versions.last_mut().unwrap();
    let Body::Task(held) = &mut version.body else {
        panic!("not a task")
    };
    held.sub_assembly = Some(SubAssembly {
        number: 1,
        started: Some(started.clone()),
    });
    let files = log.files();
    let text = files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<String>();
    for written in [
        format!("subAssemblyKey: {}", started.key),
        "subAssemblyBranch: \"feat/shelf-part\"".to_owned(),
    ] {
        assert!(text.contains(&written), "{written}: {text}");
    }
    assert_eq!(read_back(&log), log);
    let mut done = worked("shelf", Some(1), &[]);
    done["state"] = json!("done");
    write(&mut log, &json!([done]), &context(&main_agent(), 10));
    let kept = task(&log, "shelf").sub_assembly.unwrap();
    assert_eq!(kept.started, Some(started));
}

#[test]
fn an_agent_s_batch_that_gives_where_a_sub_assembly_runs_is_refused() {
    for field in ["subAssemblyKey", "subAssemblyBranch"] {
        let mut given = worked("shelf", Some(1), &[HOLD]);
        given[field] = json!("feat/shelf-part");
        let faults = read_batch(&json!([given])).unwrap_err();
        assert!(
            (faults.iter()).any(
                |fault| fault.field == field && fault.message.contains("is recorded by `loft`")
            ),
            "{faults:?}"
        );
    }
    let faults = read_batch(&json!([worked("shelf", Some(0), &[HOLD])])).unwrap_err();
    assert!(
        faults[0].message.contains("whole number from 1"),
        "{faults:?}"
    );
}

#[test]
fn a_task_with_no_sub_assembly_is_the_main_s_own_work() {
    let mut log = building();
    let tasks = [
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS]),
        worked("launch", None, &[SHELF]),
    ];
    send(&mut log, &plan(&tasks), 7);
    assert_eq!(task(&log, "launch").sub_assembly, None);
    let files = log.files();
    let launch = (files.iter().map(|(_, text)| text.as_str()))
        .find(|text| text.contains("launch"))
        .unwrap();
    assert_eq!(launch.matches("subAssembly:").count(), 2, "{launch}");
}

#[test]
fn a_sub_assembly_that_names_no_sub_assembly_of_the_split_is_refused_naming_the_number() {
    let found = refused(&building(), &json!([worked("lamp", Some(3), &[HOLD])]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(
            &found,
            "subAssembly",
            "names the sub-assembly 3, which the split does not hold: the split holds the \
             sub-assemblies 1 to 2"
        ),
        "{found:?}"
    );
}

#[test]
fn a_second_task_that_names_one_sub_assembly_is_refused_naming_the_first() {
    let mut log = building();
    write(
        &mut log,
        &json!([worked("shelf", Some(1), &[HOLD])]),
        &context(&main_agent(), 7),
    );
    let found = refused(&log, &json!([worked("again", Some(1), &[HOLD])]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(
            &found,
            "subAssembly",
            "names the sub-assembly 1 (\"The shelf\"), which the task `shelf` names already"
        ),
        "{found:?}"
    );
    let both = json!([
        worked("door", Some(2), &[OPENS]),
        worked("other", Some(2), &[OPENS])
    ]);
    let found = refused(&log, &both);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(says(&found, "subAssembly", "the task `door`"), "{found:?}");
    let rewritten = json!([
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS])
    ]);
    write(&mut log, &rewritten, &context(&main_agent(), 8));
}

#[test]
fn a_task_written_again_to_name_a_sub_assembly_another_task_names_is_refused_even_listed_first() {
    let mut log = building();
    let tasks = [
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS]),
    ];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    let shelf = log.find(&handle("shelf")).unwrap().key;
    let started = (YardLogKey::mint(), "feat/shelf-part");
    yardlog::write::sub_assembly::record_started(
        &mut log,
        shelf,
        started,
        (&main_agent(), crate::common::at(9)),
    )
    .unwrap();
    // The task `shelf`, listed before `door`, is written again naming the door's sub-assembly.
    let mut written = log.clone();
    let batch = json!([worked("shelf", Some(2), &[OPENS])]);
    let result = crate::assembly::try_write(&mut written, &batch, &context(&main_agent(), 10));
    let number = |id: &str| task(&written, id).sub_assembly.map(|sub| sub.number);
    let naming_two = ["shelf", "door"]
        .into_iter()
        .filter(|id| number(id) == Some(2))
        .count();
    assert!(
        result.is_err(),
        "written: {naming_two} tasks now name the sub-assembly 2, and the shelf's started \
         sub-assembly is {:?}",
        task(&written, "shelf").sub_assembly
    );
}

#[test]
fn a_task_written_again_to_name_the_sub_assembly_of_a_task_listed_after_it_is_refused_naming_that_task()
 {
    let mut log = building();
    let tasks = [
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS]),
    ];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    let found = refused_later(&log, &json!([worked("shelf", Some(2), &[OPENS])]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(
            &found,
            "subAssembly",
            "names the sub-assembly 2 (\"The door\"), which the task `door` names already"
        ),
        "{found:?}"
    );
}

#[test]
fn a_task_whose_sub_assembly_started_written_for_another_is_refused_naming_it_and_its_branch() {
    let mut log = building();
    let shelf = json!([worked("shelf", Some(1), &[HOLD])]);
    write(&mut log, &shelf, &context(&main_agent(), 7));
    let block = log.find(&handle("shelf")).unwrap().key;
    let key = YardLogKey::mint();
    yardlog::write::sub_assembly::record_started(
        &mut log,
        block,
        (key, "feat/shelf-part"),
        (&main_agent(), crate::common::at(8)),
    )
    .unwrap();
    // No other task names the sub-assembly 2, so only the start holds the task to its own.
    let found = refused_later(&log, &json!([worked("shelf", Some(2), &[OPENS])]));
    assert_eq!(found.len(), 1, "{found:?}");
    let started = format!(
        "is written for the sub-assembly 1 (\"The shelf\"), which started on `feat/shelf-part` \
         as {key}"
    );
    assert!(says(&found, "subAssembly", &started), "{found:?}");
}

#[test]
fn a_task_whose_sub_assembly_started_written_with_none_is_refused_and_one_not_started_is_the_main_s()
 {
    let mut log = building();
    let tasks = json!([
        worked("shelf", Some(1), &[HOLD]),
        worked("door", Some(2), &[OPENS])
    ]);
    write(&mut log, &tasks, &context(&main_agent(), 7));
    let block = log.find(&handle("shelf")).unwrap().key;
    let key = YardLogKey::mint();
    yardlog::write::sub_assembly::record_started(
        &mut log,
        block,
        (key, "feat/shelf-part"),
        (&main_agent(), crate::common::at(8)),
    )
    .unwrap();
    // `null` asks that the task name no sub-assembly; a task that leaves the field out keeps it.
    let none = |id: &str, serves: &[&str]| {
        let mut task = worked(id, None, serves);
        task["subAssembly"] = Value::Null;
        task
    };
    let found = refused_later(&log, &json!([none("shelf", &[HOLD])]));
    assert_eq!(found.len(), 1, "{found:?}");
    let started = format!(
        "is written for the sub-assembly 1 (\"The shelf\"), which started on `feat/shelf-part` \
         as {key}"
    );
    assert!(says(&found, "subAssembly", &started), "{found:?}");
    write(
        &mut log,
        &json!([none("door", &[OPENS])]),
        &context(&main_agent(), 11),
    );
    assert_eq!(task(&log, "door").sub_assembly, None, "the main's own work");
}

#[test]
fn a_task_that_leaves_a_node_of_its_sub_assembly_s_part_out_of_what_it_serves_is_refused() {
    let log = building();
    let found = refused(&log, &json!([worked("shelf", Some(1), &[HOLDS])]));
    assert_eq!(found.len(), 1, "{found:?}");
    let (field, message) = &found[0];
    assert_eq!(field, "serves");
    for words in [
        "the sub-assembly 1 (\"The shelf\")",
        &format!("requirement `{HOLD}` \"Hold the books\""),
        &format!("criterion `{FITS}` \"It fits the wall.\""),
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
    assert!(!message.contains(HOLDS), "{message}");
    for serves in [&[HOLDS, FITS][..], &[HOLD], &[SHELF]] {
        let mut written = log.clone();
        let batch = json!([worked("shelf", Some(1), serves)]);
        write(&mut written, &batch, &context(&main_agent(), 7));
    }
}

#[test]
fn a_sub_assembly_written_to_a_task_of_an_assembly_with_no_split_is_refused() {
    let at_order = json!([{"id": "t", "kind": "task", "stage": "order", "title": "t",
                           "subAssembly": 1}]);
    let found = refused(&started(), &at_order);
    assert!(
        says(&found, "subAssembly", "no agreed intent holds a split"),
        "{found:?}"
    );
    let mut plain = opened();
    let stage = json!([{"id": "s", "kind": "stage", "title": "S"}]);
    write(&mut plain, &stage, &context(&main_agent(), 1));
    let task = json!([{"id": "t", "kind": "task", "stage": "s", "title": "t", "subAssembly": 1}]);
    let found = refused(&plain, &task);
    assert!(
        says(&found, "subAssembly", "no agreed intent holds a split"),
        "{found:?}"
    );
}

#[test]
fn a_plan_that_leaves_a_sub_assembly_with_no_task_of_build_is_refused_naming_it() {
    let found = refused_sent(&building(), &plan(&[worked("shelf", Some(1), &[HOLD])]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(
            &found,
            "gate",
            "the sub-assembly 2 (\"The door\") has no task of `build` that names it"
        ),
        "{found:?}"
    );
}

#[test]
fn a_plan_whose_tasks_name_every_sub_assembly_is_written_as_any_plan_is() {
    let mut log = building();
    let mut door = worked("door", Some(2), &[OPENS]);
    door["state"] = json!("dropped");
    door["reason"] = json!("The door waits.");
    let tasks: Vec<Value> = vec![worked("shelf", Some(1), &[HOLD]), door];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    let gate = yardlog::record::line::GateId::parse("plan-approved").unwrap();
    assert_eq!(
        yardlog::assembly::gates::state(&log, &gate),
        yardlog::assembly::gates::GateState::Passed
    );
}
