//! An Assembly at Ship whose pull request is recorded `open` while no task of Ship is active waits
//! on the person's merge: it reads as waiting on the person, with the pull request it waits on,
//! and is not read as interrupted however long its agents go unheard. With its pull request closed
//! or not yet recorded, or with a task of Ship active, it is at work.

use serde_json::json;
use yardlog::YardLog;
use yardlog::assembly::standing::{State, UNHEARD, standing};
use yardlog::write::ship::pull;

use super::{approved, pull as forge};
use crate::assembly::{facts, write};
use crate::common::{at, context, main_agent};

/// The address of the pull request [`forge`] records.
const ADDRESS: &str = "https://forge.example/shelf/pull/7";

/// The state of `log`'s Assembly, the blocks it waits on, and the address of the pull request
/// whose merge it waits on.
fn read(log: &YardLog) -> (State, usize, Option<&str>) {
    let standing = standing(log, false).unwrap();
    let merge = standing.merge.map(|pull| pull.url.as_str());
    (standing.state, standing.waiting, merge)
}

/// The task `checks` of Ship made `state` by the main agent at `seconds`.
fn checks(log: &mut YardLog, state: &str, seconds: u64) {
    let task = json!([{"id": "checks", "kind": "task", "stage": "ship",
                       "title": "Wait for the checks", "state": state}]);
    write(log, &task, &context(&main_agent(), seconds));
}

#[test]
fn an_assembly_at_ship_whose_pull_request_is_recorded_open_waits_on_the_person_for_its_merge() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    assert_eq!(read(&log), (State::WaitsOnYou, 0, Some(ADDRESS)));
}

#[test]
fn an_assembly_at_ship_whose_pull_request_is_closed_or_not_yet_recorded_is_at_work() {
    let mut log = approved();
    assert_eq!(read(&log), (State::AtWork, 0, None));
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    pull(&mut log, &forge("closed", 14), &facts()).unwrap();
    assert_eq!(read(&log), (State::AtWork, 0, None));
}

#[test]
fn an_assembly_whose_pull_request_is_open_is_at_work_while_a_task_of_ship_is_active() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    checks(&mut log, "active", 14);
    assert_eq!(read(&log), (State::AtWork, 0, None));
    checks(&mut log, "done", 15);
    assert_eq!(read(&log), (State::WaitsOnYou, 0, Some(ADDRESS)));
}

#[test]
fn an_assembly_waiting_on_its_merge_is_not_read_as_interrupted_however_long_its_agents_go_unheard()
{
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    let late = at(13 + 50 * UNHEARD);
    let heard = standing(&log, false).unwrap().heard(&[Some(at(13))], late);
    assert_eq!((heard.state, heard.interrupted), (State::WaitsOnYou, None));
}
