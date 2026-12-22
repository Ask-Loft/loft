//! The runs of an Assembly's declared checks: a run is recorded in its agent's working stage of
//! each declared check a shell command runs, with its start and its end, it stands by its exit
//! code or as interrupted, keeps none of the command's output, and takes the summary the agent
//! writes without changing what was measured.

use serde_json::json;
use yardlog::YardLog;
use yardlog::assembly::checks::{RunState, state};
use yardlog::input::split_summaries;
use yardlog::log::{Run, RunEnd};
use yardlog::record::keys::RunKey;
use yardlog::write::pause::{Hold, pause};
use yardlog::write::runs::{Settled, Unrun, end, settle, start, summarize};
use yardlog::{Actor, Channel};

use crate::assembly::{CHECK, begun, facts, move_to, pass, started, write};
use crate::common::{at, context, main_agent, subagent};

/// The other check the Build stage declares.
const LINT: &str = "cargo clippy";

/// An Assembly at Build, its stage `build` active for the main agent and declaring [`CHECK`] and
/// [`LINT`].
fn building() -> YardLog {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK, LINT]}]);
    write(&mut log, &declared, &context(&main_agent(), 7));
    log
}

/// The runs of the stage `id`.
fn runs_of<'a>(log: &'a YardLog, id: &str) -> &'a [Run] {
    let file = (log.stages.iter())
        .find(|file| file.stage.id.as_str() == id)
        .unwrap();
    &file.runs
}

#[test]
fn a_run_of_a_declared_check_is_recorded_in_the_agent_s_working_stage_with_its_start_and_end() {
    let mut log = building();
    let before = log.root.revision;
    let started = start(&mut log, &main_agent(), |check| check == CHECK, at(10)).unwrap();
    let key = started.runs[0].0;
    assert_eq!(started.runs, [(key, CHECK.to_owned())]);
    assert_eq!(started.stage.as_str(), "build");
    assert_eq!(started.revision, before + 1);
    let ended = end(&mut log, &[key], (&main_agent(), at(25)), 101).unwrap();
    assert_eq!(ended, before + 2);
    let run = &runs_of(&log, "build")[0];
    assert_eq!(run.key, key);
    assert_eq!(run.check, CHECK);
    assert_eq!(run.act.at, at(10));
    assert_eq!(run.act.actor, Actor::Agent(main_agent()));
    assert_eq!(
        run.end,
        Some(RunEnd {
            at: at(25),
            exit: 101
        })
    );
}

#[test]
fn a_command_that_runs_no_declared_check_records_nothing() {
    let mut log = building();
    let before = log.clone();
    assert_eq!(start(&mut log, &main_agent(), |_| false, at(10)), None);
    assert_eq!(log, before);
    let mut plain = started();
    plain.root.assembly = None;
    let before = plain.clone();
    assert_eq!(start(&mut plain, &main_agent(), |_| true, at(10)), None);
    assert_eq!(plain, before);
}

#[test]
fn a_command_that_runs_several_declared_checks_records_a_run_of_each_with_its_one_exit_code() {
    let mut log = building();
    let before = log.root.revision;
    let started = start(&mut log, &main_agent(), |_| true, at(10)).unwrap();
    assert_eq!(started.revision, before + 1, "one command is one Act");
    let keys: Vec<RunKey> = started.runs.iter().map(|(key, _)| *key).collect();
    let ended = end(&mut log, &keys, (&main_agent(), at(25)), 1).unwrap();
    assert_eq!(ended, before + 2);
    let mut ran: Vec<(&str, i64)> = (runs_of(&log, "build").iter())
        .map(|run| (run.check.as_str(), run.end.as_ref().unwrap().exit))
        .collect();
    ran.sort_unstable();
    assert_eq!(ran, [(LINT, 1), (CHECK, 1)]);
}

#[test]
fn a_subagent_with_no_working_stage_runs_its_checks_in_its_main_agent_s() {
    let mut log = building();
    begun(&mut log, &subagent(), 10);
    let run = &runs_of(&log, "build")[0];
    assert_eq!(run.act.actor, Actor::Agent(subagent()));
}

#[test]
fn a_run_ended_with_0_passed_and_with_any_other_exit_code_failed() {
    let mut log = building();
    let passing = begun(&mut log, &main_agent(), 10);
    end(&mut log, &[passing], (&main_agent(), at(11)), 0).unwrap();
    let failing = begun(&mut log, &main_agent(), 12);
    end(&mut log, &[failing], (&main_agent(), at(13)), 1).unwrap();
    let states: Vec<RunState> = (runs_of(&log, "build").iter())
        .map(|run| state(&log, run, true, None))
        .collect();
    assert_eq!(states, [RunState::Passed, RunState::Failed]);
}

#[test]
fn a_run_with_no_end_is_interrupted_once_its_session_stopped_or_the_assembly_was_paused() {
    let mut log = building();
    begun(&mut log, &main_agent(), 10);
    let run = runs_of(&log, "build")[0].clone();
    assert_eq!(state(&log, &run, false, None), RunState::Running);
    assert_eq!(state(&log, &run, true, None), RunState::Interrupted);
    assert_eq!(
        state(&log, &run, false, Some(at(70))),
        RunState::Interrupted
    );
    assert_eq!(state(&log, &run, false, Some(at(9))), RunState::Running);
    let hold = Hold {
        at: at(20),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Page,
        recorder: None,
        reason: None,
    };
    pause(&mut log, &hold, &facts(), false).unwrap();
    assert_eq!(state(&log, &run, false, None), RunState::Interrupted);
}

#[test]
fn a_run_ended_twice_or_unknown_is_refused_and_nothing_changes() {
    let mut log = building();
    let ended = begun(&mut log, &main_agent(), 10);
    end(&mut log, &[ended], (&main_agent(), at(11)), 0).unwrap();
    let open = begun(&mut log, &main_agent(), 12);
    let before = log.clone();
    let again = end(&mut log, &[open, ended], (&main_agent(), at(13)), 1);
    assert_eq!(again, Err(Unrun::Ended(ended)));
    let unknown = RunKey::mint();
    let found = end(&mut log, &[open, unknown], (&main_agent(), at(13)), 1);
    assert_eq!(found, Err(Unrun::Unknown(unknown)));
    assert_eq!(log, before);
}

#[test]
fn the_end_a_host_tells_is_the_act_of_the_agent_that_started_the_runs_and_of_those_with_none_alone()
{
    let mut log = building();
    let sub = subagent();
    let begun = start(&mut log, &sub, |_| true, at(10)).unwrap();
    let keys: Vec<RunKey> = begun.runs.iter().map(|(key, _)| *key).collect();
    end(&mut log, &keys[..1], (&main_agent(), at(11)), 3).unwrap();
    let before = log.clone();
    let unknown = [RunKey::mint()];
    assert_eq!(settle(&mut log, &unknown, at(12), 0), Settled::NotHeld);
    assert_eq!(log, before);
    assert_eq!(settle(&mut log, &keys, at(12), 0), Settled::Ended);
    let last = log.root.acts.last().unwrap();
    assert_eq!((last.at, &last.actor), (at(12), &Actor::Agent(sub)));
    let exits = runs_of(&log, "build")
        .iter()
        .map(|run| run.end.as_ref().unwrap().exit);
    assert_eq!(exits.collect::<Vec<_>>(), [3, 0]);
    let before = log.clone();
    assert_eq!(settle(&mut log, &keys, at(13), 1), Settled::Over);
    assert_eq!(log, before);
}

#[test]
fn a_summary_is_kept_with_its_run_and_leaves_its_command_times_and_exit_code_as_measured() {
    let mut log = building();
    let key = begun(&mut log, &main_agent(), 10);
    end(&mut log, &[key], (&main_agent(), at(20)), 1).unwrap();
    let measured = runs_of(&log, "build")[0].clone();
    let batch = json!([
        {"kind": "summary", "run": key.to_string(), "markdown": "412 ran, 1 failed: `a_shelf_opens`."}
    ]);
    let (blocks, summaries) = split_summaries(&batch);
    assert_eq!(blocks, json!([]));
    summarize(&mut log, &summaries.unwrap()).unwrap();
    let run = &runs_of(&log, "build")[0];
    assert_eq!(
        run.summary.as_deref(),
        Some("412 ran, 1 failed: `a_shelf_opens`.")
    );
    assert_eq!(
        (&run.check, &run.act, &run.end),
        (&measured.check, &measured.act, &measured.end)
    );
}

#[test]
fn a_summary_that_names_no_run_of_yard_log_is_refused_and_one_that_does_not_read_names_its_place() {
    let mut log = building();
    let before = log.clone();
    let unknown = RunKey::mint();
    let batch = json!([{"kind": "summary", "run": unknown.to_string(), "markdown": "Ran."}]);
    let faults = summarize(&mut log, &split_summaries(&batch).1.unwrap()).unwrap_err();
    assert_eq!(faults[0].block, "#1");
    assert!(faults[0].message.contains(&unknown.to_string()));
    assert_eq!(log, before);
    let batch = json!([{"id": "n", "kind": "note", "stage": "build", "markdown": "A note."},
                       {"kind": "summary", "run": "not a key"}]);
    let (blocks, read) = split_summaries(&batch);
    assert_eq!(blocks.as_array().unwrap().len(), 1);
    let fields: Vec<(String, String)> = (read.unwrap_err().into_iter())
        .map(|fault| (fault.block, fault.field))
        .collect();
    assert!(
        fields.contains(&("#2".to_owned(), "run".to_owned())),
        "{fields:?}"
    );
    assert!(
        fields.contains(&("#2".to_owned(), "markdown".to_owned())),
        "{fields:?}"
    );
}
