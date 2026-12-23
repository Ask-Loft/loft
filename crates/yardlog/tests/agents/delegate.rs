//! A T3 delegate, the main agent of a session that an agent launched through T3 Code, works for
//! its launcher's stage while it has none of its own.

use loft_common::yaml::{Out, write as yaml};
use serde_json::{Value, json};
use yardlog::session::consult::{Call, Class, Consultation, Sums};
use yardlog::session::totals::Who;
use yardlog::{Agent, Delegate, Lineage, StageKey, YardLog, stages};

use crate::common::{context, main_agent, opened, write};

/// The delegate `main_agent` launched.
fn delegate() -> Agent {
    Agent::main_in("claude-code", "child")
}

/// The delegate the delegate launched, in another host.
fn grandchild() -> Agent {
    Agent::main_in("codex", "grandchild")
}

fn launcher(agent: &Agent) -> Value {
    let delegate = Delegate {
        launcher: Some(agent.clone()),
        role: None,
    };
    delegate.json()
}

/// The links of the machine: `child` launched by `launched_by` and `grandchild` by `child`.
fn links(launched_by: &Agent) -> Vec<u8> {
    json!({ "links": {
        "child": launcher(launched_by),
        "codex~grandchild": launcher(&delegate()),
        "lost": { "launcher": "unknown", "role": "review" },
    }})
    .to_string()
    .into_bytes()
}

fn linked(log: &mut YardLog, launched_by: &Agent) {
    log.lineage = Lineage::read(None, Some(&links(launched_by)));
}

fn stage(id: &str, status: &str) -> Value {
    json!({"id": id, "kind": "stage", "title": id, "status": status})
}

fn key(log: &YardLog, id: &str) -> StageKey {
    let mut files = log.stages.iter();
    let file = files.find(|file| file.stage.id.as_str() == id).unwrap();
    file.stage.key.stage()
}

/// Stage `build`, active and the launcher's, with the launch it made linked.
fn launched() -> YardLog {
    let mut log = opened();
    let batch = json!([stage("build", "active"), stage("review", "planned")]);
    write(&mut log, &batch, &context(&main_agent(), 1));
    linked(&mut log, &main_agent());
    log
}

fn working(log: &YardLog, agent: &Agent) -> Option<StageKey> {
    stages::working_stage(log, agent, None)
}

#[test]
fn a_delegate_with_no_stage_of_its_own_works_in_the_stage_its_launcher_works_in_now() {
    let mut log = launched();
    let build = key(&log, "build");
    assert_eq!(working(&log, &delegate()), Some(build));
    assert_eq!(stages::own_stage(&log, &delegate(), None), None);
    let batch = json!([stage("build", "done"), stage("review", "active")]);
    write(&mut log, &batch, &context(&main_agent(), 2));
    assert_eq!(working(&log, &delegate()), Some(key(&log, "review")));
    log.lineage = Lineage::default();
    assert_eq!(working(&log, &delegate()), None);
}

#[test]
fn a_delegate_s_subagent_works_in_the_launcher_s_stage_where_neither_has_one() {
    let log = launched();
    let sub = Agent::sub("child", "worker-1", "worker");
    assert_eq!(working(&log, &sub), Some(key(&log, "build")));
    assert_eq!(
        stages::starting_stage(&log, &sub, None),
        Some(key(&log, "build"))
    );
}

#[test]
fn a_delegate_of_a_delegate_works_for_the_first_launcher_up_the_chain_that_has_a_stage() {
    let mut log = launched();
    assert_eq!(working(&log, &grandchild()), Some(key(&log, "build")));
    write(
        &mut log,
        &json!([stage("middle", "active")]),
        &context(&delegate(), 2),
    );
    assert_eq!(working(&log, &grandchild()), Some(key(&log, "middle")));
}

#[test]
fn a_stage_is_found_through_no_more_launchers_than_are_asked_for() {
    let log = launched();
    let build = Some(key(&log, "build"));
    let through = |agent: &Agent, launchers| stages::stage_through(&log, agent, launchers);
    assert_eq!(through(&main_agent(), 0), build);
    assert_eq!([0, 1].map(|most| through(&delegate(), most)), [None, build]);
    let chained = [0, 1, 2].map(|most| through(&grandchild(), most));
    assert_eq!(chained, [None, None, build]);
}

#[test]
fn a_delegate_s_own_stage_or_assigned_task_comes_before_its_launcher_s_stage() {
    let mut log = launched();
    let assigned = json!([{
        "id": "read", "kind": "task", "stage": "review", "title": "read", "state": "active",
        "assignee": {"host": "claude-code", "session": "child"}
    }]);
    write(&mut log, &assigned, &context(&delegate(), 2));
    let review = key(&log, "review");
    assert_eq!(working(&log, &delegate()), Some(review));
    // A subagent of it with no work of its own works for what the delegate works for.
    let sub = Agent::sub("child", "worker-1", "worker");
    assert_eq!(working(&log, &sub), Some(review));

    let mut log = launched();
    let own = json!([stage("own", "active")]);
    write(&mut log, &own, &context(&delegate(), 2));
    assert_eq!(working(&log, &delegate()), Some(key(&log, "own")));
}

#[test]
fn a_delegate_whose_launcher_is_not_known_has_only_a_stage_of_its_own() {
    let mut log = launched();
    let lost = Agent::main("lost");
    assert_eq!(working(&log, &lost), None);
    write(
        &mut log,
        &json!([stage("own", "active")]),
        &context(&lost, 2),
    );
    assert_eq!(working(&log, &lost), Some(key(&log, "own")));
}

#[test]
fn a_delegate_has_no_stage_in_a_yard_log_that_holds_none_its_launcher_works_in() {
    let mut elsewhere = opened();
    let batch = json!([stage("theirs", "active")]);
    write(
        &mut elsewhere,
        &batch,
        &context(&Agent::main("session-z"), 1),
    );
    linked(&mut elsewhere, &main_agent());
    assert_eq!(working(&elsewhere, &delegate()), None);
}

#[test]
fn a_delegate_a_subagent_launched_works_in_that_subagent_s_stage() {
    let mut log = launched();
    let sub = Agent::sub("session-a", "worker-1", "worker");
    linked(&mut log, &sub);
    assert_eq!(working(&log, &delegate()), Some(key(&log, "build")));
    write(
        &mut log,
        &json!([stage("subs", "active")]),
        &context(&sub, 2),
    );
    assert_eq!(working(&log, &delegate()), Some(key(&log, "subs")));
}

#[test]
fn launchers_that_name_each_other_end_with_no_stage() {
    let mut log = opened();
    linked(&mut log, &grandchild());
    assert_eq!(working(&log, &delegate()), None);
}

#[test]
fn a_session_that_continues_a_delegate_s_is_a_delegate_of_the_same_launcher() {
    let mut log = launched();
    log.lineage = Lineage::read(
        Some(br#"{"child-2": "child", "session-a2": "session-a"}"#),
        Some(&links(&main_agent())),
    );
    let continuing = Agent::main("child-2");
    let found = log.lineage.delegate(&continuing).unwrap();
    assert_eq!(found.launcher, Some(main_agent()));
    assert_eq!(working(&log, &continuing), Some(key(&log, "build")));
    assert_eq!(log.lineage.delegate(&main_agent()), None);
    // The launcher's own session continued: it still owns the stage the delegate works for.
    let batch = json!([stage("build", "done"), stage("review", "active")]);
    write(&mut log, &batch, &context(&Agent::main("session-a2"), 3));
    assert_eq!(working(&log, &continuing), Some(key(&log, "review")));
}

#[test]
fn a_role_that_names_no_kind_of_child_is_read_as_none() {
    for (role, kind) in [
        ("main", "delegate"),
        (" ", "delegate"),
        (" review ", "review"),
    ] {
        let read = Delegate::read(&json!({"launcher": "unknown", "role": role})).unwrap();
        assert_eq!(read.kind(), kind, "{role:?}");
    }
}

#[test]
fn a_delegate_reads_back_as_it_was_written() {
    let sub = Agent::sub_in("codex", "s1", "a1", "worker");
    let known = Delegate {
        launcher: Some(sub),
        role: Some("review".to_owned()),
    };
    let unknown = Delegate {
        launcher: None,
        role: None,
    };
    for delegate in [&known, &unknown] {
        assert_eq!(Delegate::read(&delegate.json()).as_ref(), Some(delegate));
    }
    assert_eq!(
        yaml(&Out::Mapping(vec![("delegate", known.yaml())])),
        "delegate:\n  launcher:\n    host: codex\n    session: \"s1\"\n    agent: \"a1\"\n    \
         agentType: \"worker\"\n  role: \"review\"\n"
    );
    assert_eq!(
        yaml(&Out::Mapping(vec![("delegate", unknown.yaml())])),
        "delegate:\n  launcher: unknown\n"
    );
}

#[test]
fn what_is_no_link_is_passed_over() {
    let kept = Lineage::read(
        None,
        Some(br#"{"links": {"a": 1, "b": {"launcher": {"host": "codex"}}, "c": {}}}"#),
    );
    for session in ["a", "b", "c"] {
        assert_eq!(
            kept.delegate(&Agent::main(session)),
            None,
            "session {session}"
        );
    }
    let broken = Lineage::read(None, Some(b"[]"));
    assert_eq!(broken, Lineage::default());
}

#[test]
fn the_calls_of_a_t3_delegate_are_summed_under_its_role_and_never_under_the_main_agent() {
    let delegate = |role: Option<&str>| Delegate {
        launcher: Some(Agent::main("s9")),
        role: role.map(str::to_owned),
    };
    let explore = Who::Sub {
        id: "a1".to_owned(),
        kind: "Explore".to_owned(),
    };
    let mut summed = Sums::default();
    for (session, launch) in [
        ("s1", None),
        ("s2", Some(delegate(Some("review")))),
        ("s3", Some(delegate(Some("review")))),
        ("s4", Some(delegate(None))),
    ] {
        let mut consultation = Consultation::new(session, "claude-code");
        consultation.delegate = launch;
        for (who, id) in [(&Who::Main, "c1"), (&explore, "c2")] {
            let call = Call {
                at: "2026-01-01T10:00:00Z".parse().unwrap(),
                who,
                id,
                reads: &[Class::Spec],
                edits: &[],
                loft_read: false,
            };
            consultation.start(&call, None);
        }
        summed.add(&consultation);
    }
    let reads: Vec<(&str, u64)> = summed
        .agents
        .iter()
        .map(|(kind, agent)| (kind.as_str(), agent.counts.spec_reads))
        .collect();
    let apart = [("Explore", 4), ("delegate", 1), ("main", 1), ("review", 2)];
    assert_eq!(reads, apart);
}

#[test]
fn a_subagent_of_a_session_that_is_no_delegate_s_has_no_stage_from_its_main_agent_s_task() {
    let mut log = launched();
    let assigned = json!([{
        "id": "read", "kind": "task", "stage": "review", "title": "read", "state": "active",
        "assignee": {"host": "claude-code", "session": "worker"}
    }]);
    write(&mut log, &assigned, &context(&Agent::main("worker"), 2));
    let main = Agent::main("worker");
    assert_eq!(working(&log, &main), Some(key(&log, "review")));
    let sub = Agent::sub("worker", "a1", "Explore");
    assert_eq!(working(&log, &sub), None);
}

#[test]
fn a_delegate_s_subagent_works_in_its_active_stage_before_that_of_its_task_and_in_neither_of_two() {
    let mut log = launched();
    let sub = Agent::sub("child", "worker-1", "worker");
    let task = |id: &str, stage: &str| {
        json!({"id": id, "kind": "task", "stage": stage, "title": id, "state": "active",
            "assignee": {"host": "claude-code", "session": "child"}})
    };
    let first = json!([task("read", "review")]);
    write(&mut log, &first, &context(&delegate(), 2));
    assert_eq!(working(&log, &sub), Some(key(&log, "review")));
    let second = json!([task("fix", "build")]);
    write(&mut log, &second, &context(&delegate(), 3));
    // Its launcher works in `build`, but nothing says which of its two tasks the subagent serves.
    assert_eq!(working(&log, &sub), None);
    let own = json!([stage("own", "active")]);
    write(&mut log, &own, &context(&delegate(), 4));
    assert_eq!(working(&log, &sub), Some(key(&log, "own")));
}
