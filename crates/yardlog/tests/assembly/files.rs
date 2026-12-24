//! An Assembly's Yard Log as files: every field `yardlog/3` adds written in the root and in the
//! stages' files, and read back as it was written.

use std::collections::BTreeMap;

use serde_json::json;
use yardlog::YardLog;
use yardlog::codec::{ROOT, stage_file};
use yardlog::log::{Given, Run, RunEnd};
use yardlog::record::assembly::{
    Commit, CycleEnd, Deed, Dropped, Ending, FileChange, Merged, Pause, PausedBy, Pin, PullRequest,
    Resume, Return,
};
use yardlog::record::body::{Body, Issue, TakenBy, Verdict};
use yardlog::record::keys::{CycleKey, PauseKey, PullKey, ReturnKey, RunKey};
use yardlog::record::line::StationId;
use yardlog::write::respond::{self, Reply};
use yardlog::{Act, Actor, Channel};

use super::{read_back, started, write};
use crate::common::{at, context, handle, main_agent, person};

fn files(log: &YardLog) -> BTreeMap<String, String> {
    log.files().into_iter().collect()
}

fn station(id: &str) -> StationId {
    StationId::parse(id).unwrap()
}

fn ada() -> Actor {
    Actor::Person {
        name: "Ada".to_owned(),
        email: "ada@example.com".to_owned(),
    }
}

fn act(seconds: u64, actor: Actor) -> Act {
    Act {
        at: at(seconds),
        revision: 1,
        actor,
    }
}

/// An Assembly with a block of every kind `yardlog/3` adds a field to, a rejection that names
/// a station, a run, and every record of its section.
fn full() -> YardLog {
    let mut log = started();
    blocks(&mut log);
    run(&mut log);
    returned(&mut log);
    records(&mut log);
    log
}

/// A block of every kind `yardlog/3` adds a field to, and a rejection that names a station.
fn blocks(log: &mut YardLog) {
    write(
        log,
        &json!([
            {"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
             "markdown": "A shelf.", "gate": "intent-agreed"},
            {"id": "q1", "kind": "question", "stage": "order", "prompt": "Which?", "header": "Pick",
             "options": [{"label": "A"}, {"label": "B"}], "roles": ["analyst"]},
            {"id": "d1", "kind": "decision", "stage": "order", "title": "D", "consequence": "C",
             "takenBy": "agent", "bearsOn": ["01a1646f-546d-7042-befd-ea4a4433bbd3"]},
            {"id": "spec", "kind": "approval", "stage": "specify", "title": "Spec diff",
             "markdown": "The diff.", "gate": "spec-approved"},
            {"id": "build", "kind": "stage", "title": "Build", "checks": ["cargo nextest run"]},
            {"id": "plan", "kind": "plan", "stage": "build", "title": "Plan", "markdown": "1.",
             "gate": "plan-approved"},
            {"id": "q2", "kind": "question", "stage": "qa", "prompt": "Where?", "header": "Issue",
             "issue": {"review": "The shelf sags."}},
            {"id": "t1", "kind": "task", "stage": "build", "title": "Fix the sag",
             "state": "done", "serves": ["01a1646f-546d-7042-befd-ea4a4433bbd3"], "closes": "q2"},
            {"id": "t2", "kind": "task", "stage": "build", "title": "Paint the shelf",
             "state": "dropped", "reason": "Bare wood was asked for.",
             "serves": ["01a1646f-546d-7042-befd-ea4a4433bbd3"]}
        ]),
        &context(&main_agent(), 1),
    );
    let spec = log.find(&handle("spec")).unwrap().key;
    respond::answer(
        log,
        &[Reply {
            block: spec,
            given: Given::Outcome {
                verdict: Verdict::Rejected,
                reason: Some("Start over.".to_owned()),
                station: Some(station("order")),
            },
        }],
        &person(Channel::Terminal, 2),
    )
    .unwrap();
}

/// A failed run of QA's check, with its summary.
fn run(log: &mut YardLog) {
    let qa = log
        .stages
        .iter_mut()
        .find(|file| file.stage.id.as_str() == "qa")
        .unwrap();
    qa.runs.push(Run {
        key: RunKey::mint(),
        check: "cargo nextest run".to_owned(),
        act: act(3, Actor::Agent(main_agent())),
        end: Some(RunEnd {
            at: at(9),
            exit: 101,
        }),
        summary: Some("2 failed.".to_owned()),
    });
}

/// The first cycle ended by a return to Intent, with its commits, and the cycle it started.
fn returned(log: &mut YardLog) {
    let assembly = log.root.assembly.as_mut().unwrap();
    let ret = ReturnKey::mint();
    assembly.cycles[0].end = Some(CycleEnd {
        act: act(4, ada()),
        how: Ending::Returned(ret),
        head: Some("c1".to_owned()),
        commits: vec![Commit {
            hash: "c1".to_owned(),
            subject: "Add the shelf".to_owned(),
            author: "Ada <ada@example.com>".to_owned(),
            at: at(3),
            files: vec![FileChange {
                path: "shelf.rs".to_owned(),
                added: 12,
                removed: 3,
            }],
        }],
    });
    assembly.returns.push(Return {
        key: ret,
        deed: deed(),
        from: station("specify"),
        to: station("order"),
        reason: "Start over.".to_owned(),
        rejections: Vec::new(),
        issues: Vec::new(),
    });
    assembly.cycles.push(yardlog::record::assembly::Cycle {
        key: CycleKey::mint(),
        station: station("order"),
        act: act(4, ada()),
        head: Some("c1".to_owned()),
        end: None,
    });
}

/// What the person did, recorded for them in the terminal by the main agent.
fn deed() -> Deed {
    Deed {
        act: act(4, ada()),
        channel: Some(Channel::Terminal),
        recorder: Some(main_agent()),
    }
}

/// A pause by an interruption and its resume, a pin, a pull request, a drop and a merge.
fn records(log: &mut YardLog) {
    let view = log.root.stages[0].key.block();
    let request = log.root.stages[4].key.block();
    let assembly = log.root.assembly.as_mut().unwrap();
    assembly.pauses.push(Pause {
        key: PauseKey::mint(),
        by: PausedBy::Interruption,
        deed: Deed {
            act: act(6, Actor::Agent(main_agent())),
            channel: None,
            recorder: None,
        },
        since: Some(at(5)),
        reason: Some("Usage limit.".to_owned()),
        head: Some("c1".to_owned()),
        resumed: Some(Resume {
            deed: deed(),
            model: Some("claude-opus-5-5".to_owned()),
        }),
    });
    assembly.pins.push(Pin {
        act: act(7, ada()),
        view,
        state_root: "d9cb9f74".to_owned(),
        commit: Some("c1".to_owned()),
    });
    assembly.pulls.push(PullRequest {
        key: PullKey::mint(),
        act: act(8, Actor::Agent(main_agent())),
        request,
        url: "https://example.com/pull/7".to_owned(),
        number: 7,
        state: "MERGED".to_owned(),
        commit: Some("c2".to_owned()),
    });
    assembly.dropped = Some(Dropped {
        act: act(9, Actor::Agent(main_agent())),
        reason: "Not needed.".to_owned(),
        head: Some("c2".to_owned()),
    });
    assembly.merged = Some(Merged {
        act: act(10, Actor::Agent(main_agent())),
        commit: "m1".to_owned(),
        at: Some(at(10)),
    });
}

#[test]
fn an_assembly_s_yard_log_reads_back_from_its_files_as_it_was_written() {
    let log = full();
    assert_eq!(read_back(&log), log);
}

#[test]
fn an_assembly_s_yard_log_is_written_in_the_current_format_with_its_assembly_section() {
    let log = full();
    let root = &files(&log)[ROOT];
    assert!(root.starts_with("format: yardlog/4\n"), "{root}");
    assert!(
        root.contains("\nassembly:\n  name: \"A shelf for books\"\n"),
        "{root}"
    );
    assert!(root.contains("    name: greenfield\n"), "{root}");
}

#[test]
fn a_stage_holds_its_station_and_a_rewrite_with_no_station_keeps_it() {
    let log = full();
    let build = log.find(&handle("build")).unwrap();
    let Body::Stage(stage) = &build.current().body else {
        unreachable!()
    };
    assert_eq!(stage.station.as_ref().unwrap().as_str(), "build");
    assert_eq!(stage.checks, ["cargo nextest run"]);
}

#[test]
fn a_decision_written_as_the_agent_s_records_the_agent_and_its_model() {
    let log = full();
    let Body::Decision(decision) = &log.find(&handle("d1")).unwrap().current().body else {
        unreachable!()
    };
    assert_eq!(
        decision.taken_by,
        Some(TakenBy::Agent {
            agent: main_agent(),
            model: Some("claude-opus-5-5".to_owned()),
        })
    );
    assert_eq!(decision.bears_on.len(), 1);
}

#[test]
fn a_task_made_done_records_the_branch_s_head_and_the_issue_it_closes() {
    let log = full();
    let Body::Task(task) = &log.find(&handle("t1")).unwrap().current().body else {
        unreachable!()
    };
    assert_eq!(task.commit.as_deref(), Some("c1"));
    assert_eq!(task.closes, Some(log.find(&handle("q2")).unwrap().key));
    let Body::Question(question) = &log.find(&handle("q2")).unwrap().current().body else {
        unreachable!()
    };
    assert_eq!(
        question.issue,
        Some(Issue::Review("The shelf sags.".to_owned()))
    );
}

#[test]
fn a_task_rewritten_without_closes_keeps_the_issue_it_named() {
    let mut log = full();
    write(
        &mut log,
        &json!([{"id": "t1", "kind": "task", "stage": "build", "title": "Fix the sag at last",
                 "state": "done"}]),
        &context(&main_agent(), 5),
    );
    let Body::Task(task) = &log.find(&handle("t1")).unwrap().current().body else {
        unreachable!()
    };
    assert_eq!(task.title, "Fix the sag at last");
    assert_eq!(task.closes, Some(log.find(&handle("q2")).unwrap().key));
}

#[test]
fn a_question_written_with_no_roles_has_none() {
    let log = full();
    let roles = |id: &str| {
        let Body::Question(question) = &log.find(&handle(id)).unwrap().current().body else {
            unreachable!()
        };
        question.roles.clone()
    };
    assert_eq!(roles("q1"), ["analyst"]);
    assert_eq!(roles("q2"), Vec::<String>::new());
}

#[test]
fn an_assembly_section_whose_line_is_not_greenfield_is_refused_naming_the_line() {
    let mut written = files(&full());
    let root = written[ROOT].replace("    name: greenfield\n", "    name: brownfield\n");
    written.insert(ROOT.to_owned(), root);
    let refused = YardLog::read(written[ROOT].as_bytes(), |name| {
        written.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap_err();
    assert!(refused.to_string().contains("`brownfield`"), "{refused}");
}

#[test]
fn a_pause_names_a_main_s_return_where_its_cause_is_main_and_nowhere_else() {
    let log = full();
    let written = files(&log);
    let read = |root: String| {
        let mut files = written.clone();
        files.insert(ROOT.to_owned(), root);
        YardLog::read(files[ROOT].as_bytes(), |name| {
            files.get(name).map(|text| text.clone().into_bytes())
        })
        .map(|_| ())
    };
    let cause = (written[ROOT].lines())
        .find(|line| line.trim_start() == "cause: interruption")
        .unwrap();
    let indent = &cause[..cause.len() - cause.trim_start().len()];
    let unnamed = read(written[ROOT].replace(cause, &format!("{indent}cause: main")));
    let refused = unnamed.unwrap_err().to_string();
    assert!(
        refused.contains("names the main's Yard Log and the return"),
        "{refused}"
    );
    let back = ReturnKey::mint();
    let named = format!(
        "{cause}\n{indent}main: {}\n{indent}return: {back}",
        log.root.key
    );
    let refused = read(written[ROOT].replace(cause, &named))
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("only a pause by a main Assembly's return"),
        "{refused}"
    );
    let by_main = named.replace("cause: interruption", "cause: main");
    assert_eq!(read(written[ROOT].replace(cause, &by_main)), Ok(()));
}

#[test]
fn a_return_an_earlier_loft_recorded_with_its_one_rejection_reads_as_recording_it() {
    let mut log = full();
    let rejected = log.find(&handle("spec")).unwrap().responses[0].key;
    log.root.assembly.as_mut().unwrap().returns[0].rejections = vec![rejected];
    let mut written = files(&log);
    let listed = format!("      rejections:\n        - {rejected}\n");
    assert!(written[ROOT].contains(&listed), "{}", written[ROOT]);
    let root = written[ROOT].replace(&listed, &format!("      rejection: {rejected}\n"));
    written.insert(ROOT.to_owned(), root);
    let read = YardLog::read(written[ROOT].as_bytes(), |name| {
        written.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap();
    assert_eq!(read.assembly().unwrap().returns[0].rejections, [rejected]);
    assert_eq!(read, log);
}

/// The files of an Assembly's Yard Log holding the task `t1` and the note `n1` at Intent, the name
/// of their stage's file, and the key of the note's version.
fn a_task_and_a_note() -> (BTreeMap<String, String>, String, String) {
    let mut log = started();
    let batch = json!([
        {"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "open"},
        {"id": "n1", "kind": "note", "stage": "order", "title": "n1", "markdown": "Noted."}
    ]);
    write(&mut log, &batch, &context(&main_agent(), 5));
    let order = log
        .root
        .stages
        .iter()
        .find(|stage| stage.id == handle("order"));
    let note = log.find(&handle("n1")).unwrap().versions[0].key;
    (
        files(&log),
        stage_file(order.unwrap().key),
        note.to_string(),
    )
}

/// What reading `written` refuses: its file, its line and its message.
pub fn refused(written: &BTreeMap<String, String>) -> (String, Option<usize>, String) {
    let error = YardLog::read(written[ROOT].as_bytes(), |name| {
        written.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap_err();
    let line = error.error.position.map(|position| position.line);
    (error.file, line, error.error.message)
}

#[test]
fn a_cycle_on_a_version_of_a_block_other_than_a_task_is_refused_at_its_line() {
    let (mut written, order, note) = a_task_and_a_note();
    let text = written[&order].clone();
    let task_s = text
        .lines()
        .find(|line| line.trim_start().starts_with("cycle: "));
    let cycle = task_s.unwrap().trim_start().to_owned();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let at = lines
        .iter()
        .position(|line| line.ends_with(&format!("- key: {note}")));
    let at = at.unwrap() + 1;
    let indent = " ".repeat(lines[at - 1].find("key").unwrap());
    lines.insert(at, format!("{indent}{cycle}"));
    written.insert(order.clone(), format!("{}\n", lines.join("\n")));
    let (file, line, message) = refused(&written);
    assert_eq!((file, line), (order, Some(at + 1)), "{message}");
    assert!(message.contains("`cycle`"), "{message}");
}

#[test]
fn a_cycle_that_names_no_cycle_of_the_assembly_is_refused_at_its_line() {
    let (mut written, order, _) = a_task_and_a_note();
    let text = written[&order].clone();
    let task_s = text
        .lines()
        .position(|line| line.trim_start().starts_with("cycle: "));
    let at = task_s.unwrap();
    let absent = "01a1646f-0000-7000-8000-000000000000";
    let lines: Vec<String> = text
        .lines()
        .enumerate()
        .map(|(index, line)| {
            if index == at {
                format!("{}cycle: {absent}", &line[..line.find("cycle").unwrap()])
            } else {
                line.to_owned()
            }
        })
        .collect();
    written.insert(order.clone(), format!("{}\n", lines.join("\n")));
    let (file, line, message) = refused(&written);
    assert_eq!((file, line), (order, Some(at + 1)), "{message}");
    assert!(message.contains(absent), "{message}");
}

#[test]
fn a_cycle_in_yard_log_of_the_third_format_is_refused_at_its_line() {
    let (mut written, order, _) = a_task_and_a_note();
    let root = written[ROOT].replacen("format: yardlog/4", "format: yardlog/3", 1);
    written.insert(ROOT.to_owned(), root);
    let task_s = written[&order]
        .lines()
        .position(|line| line.trim_start().starts_with("cycle: "));
    let (file, line, message) = refused(&written);
    assert_eq!((file, line), (order, task_s.map(|at| at + 1)), "{message}");
    assert!(message.contains("yardlog/3"), "{message}");
}

#[test]
fn the_versions_of_a_yard_log_of_the_third_format_record_no_cycle_and_its_next_write_records_one() {
    let mut log = started();
    let task =
        json!([{"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "open"}]);
    write(&mut log, &task, &context(&main_agent(), 5));
    let third: BTreeMap<String, String> = files(&log)
        .into_iter()
        .map(|(name, text)| {
            let kept: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim_start().starts_with("cycle: "))
                .collect();
            let text = format!("{}\n", kept.join("\n")).replacen(
                "format: yardlog/4",
                "format: yardlog/3",
                1,
            );
            (name, text)
        })
        .collect();
    assert!(
        third[ROOT].starts_with("format: yardlog/3\n"),
        "{}",
        third[ROOT]
    );
    let mut read = YardLog::read(third[ROOT].as_bytes(), |name| {
        third.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap();
    assert_eq!(read.find(&handle("t1")).unwrap().versions[0].cycle, None);
    let again =
        json!([{"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "active"}]);
    write(&mut read, &again, &context(&main_agent(), 6));
    let versions = &read.find(&handle("t1")).unwrap().versions;
    assert_eq!(versions[0].cycle, None, "the version written before it");
    assert_eq!(
        versions[1].cycle,
        Some(read.assembly().unwrap().current().unwrap().key),
        "the version written after it"
    );
}

#[test]
fn a_rejection_keeps_the_station_it_names() {
    let log = full();
    let spec = log.find(&handle("spec")).unwrap();
    assert!(matches!(
        &spec.responses[0].given,
        Given::Outcome { station: Some(station), .. } if station.as_str() == "order"
    ));
}
