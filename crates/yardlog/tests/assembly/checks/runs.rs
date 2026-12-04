//! The runs of an Assembly's declared checks: a shell command runs a check whose command line
//! appears in it whole, the run is recorded in its agent's working stage with its start and its
//! end, it stands by its exit code or as interrupted, keeps none of the command's output, and
//! takes the summary the agent writes without changing what was measured.

use serde_json::json;
use yardlog::YardLog;
use yardlog::assembly::checks::{RunState, runs, state};
use yardlog::input::split_summaries;
use yardlog::log::{Run, RunEnd};
use yardlog::write::pause::{Hold, pause};
use yardlog::write::runs::{Unrun, end, start, summarize};
use yardlog::{Actor, Channel};

use crate::assembly::{facts, move_to, pass, started, write};
use crate::common::{at, context, main_agent, subagent};

/// The check the Build stage declares.
const CHECK: &str = "cargo nextest run";

/// An Assembly at Build, its stage `build` active for the main agent and declaring [`CHECK`].
fn building() -> YardLog {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK]}]);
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
fn a_shell_command_runs_a_declared_check_when_the_check_s_command_line_appears_in_it_whole() {
    for command in [
        "cargo nextest run",
        "cd crates && cargo nextest run --workspace",
        "RUST_LOG=debug cargo nextest run|tail -5",
        "(cargo nextest run)",
    ] {
        assert!(runs(command, CHECK), "{command}");
    }
    for command in [
        "cargo nextest",
        "cargo nextest run-ignored",
        "xcargo nextest run",
        "echo 'cargo nextest runs'",
    ] {
        assert!(!runs(command, CHECK), "{command}");
    }
    assert!(!runs("cargo nextest run", "  "));
}

#[test]
fn a_run_of_a_declared_check_is_recorded_in_the_agent_s_working_stage_with_its_start_and_end() {
    let mut log = building();
    let before = log.root.revision;
    let command = "cd crates && cargo nextest run --workspace";
    let started = start(&mut log, &main_agent(), command, at(10)).unwrap();
    assert_eq!(started.check, CHECK);
    assert_eq!(started.stage.as_str(), "build");
    assert_eq!(started.revision, before + 1);
    let ended = end(&mut log, started.key, (&main_agent(), at(25)), 101).unwrap();
    assert_eq!(ended, before + 2);
    let run = &runs_of(&log, "build")[0];
    assert_eq!(run.key, started.key);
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
    assert_eq!(start(&mut log, &main_agent(), "cargo build", at(10)), None);
    assert_eq!(log, before);
    let mut plain = started();
    plain.root.assembly = None;
    let before = plain.clone();
    assert_eq!(start(&mut plain, &main_agent(), CHECK, at(10)), None);
    assert_eq!(plain, before);
}

#[test]
fn a_subagent_with_no_working_stage_runs_its_checks_in_its_main_agent_s() {
    let mut log = building();
    let started = start(&mut log, &subagent(), CHECK, at(10)).unwrap();
    assert_eq!(started.stage.as_str(), "build");
    let run = &runs_of(&log, "build")[0];
    assert_eq!(run.act.actor, Actor::Agent(subagent()));
}

#[test]
fn a_run_ended_with_0_passed_and_with_any_other_exit_code_failed() {
    let mut log = building();
    let passing = start(&mut log, &main_agent(), CHECK, at(10)).unwrap().key;
    end(&mut log, passing, (&main_agent(), at(11)), 0).unwrap();
    let failing = start(&mut log, &main_agent(), CHECK, at(12)).unwrap().key;
    end(&mut log, failing, (&main_agent(), at(13)), 1).unwrap();
    let states: Vec<RunState> = (runs_of(&log, "build").iter())
        .map(|run| state(&log, run, true, None))
        .collect();
    assert_eq!(states, [RunState::Passed, RunState::Failed]);
}

#[test]
fn a_run_with_no_end_is_interrupted_once_its_session_stopped_or_the_assembly_was_paused() {
    let mut log = building();
    start(&mut log, &main_agent(), CHECK, at(10)).unwrap();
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
fn a_run_keeps_none_of_the_command_s_output_nor_the_rest_of_its_command_line() {
    let mut log = building();
    let command = "cd crates && SECRET=hunter2 cargo nextest run --workspace";
    let key = start(&mut log, &main_agent(), command, at(10)).unwrap().key;
    end(&mut log, key, (&main_agent(), at(11)), 0).unwrap();
    let text: String = log.files().into_iter().map(|(_, text)| text).collect();
    assert!(text.contains(CHECK), "{text}");
    for kept in ["hunter2", "--workspace", "cd crates"] {
        assert!(!text.contains(kept), "{kept} is kept:\n{text}");
    }
}

#[test]
fn a_run_ended_twice_or_unknown_is_refused_and_nothing_changes() {
    let mut log = building();
    let key = start(&mut log, &main_agent(), CHECK, at(10)).unwrap().key;
    end(&mut log, key, (&main_agent(), at(11)), 0).unwrap();
    let before = log.clone();
    let again = end(&mut log, key, (&main_agent(), at(12)), 1);
    assert_eq!(again, Err(Unrun::Ended(key)));
    let unknown = yardlog::record::keys::RunKey::mint();
    let found = end(&mut log, unknown, (&main_agent(), at(12)), 1);
    assert_eq!(found, Err(Unrun::Unknown(unknown)));
    assert_eq!(log, before);
}

#[test]
fn a_summary_is_kept_with_its_run_and_leaves_its_command_times_and_exit_code_as_measured() {
    let mut log = building();
    let key = start(&mut log, &main_agent(), CHECK, at(10)).unwrap().key;
    end(&mut log, key, (&main_agent(), at(20)), 1).unwrap();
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
    let unknown = yardlog::record::keys::RunKey::mint();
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
