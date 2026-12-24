//! An Assembly's records through the commands: a task serves, and a decision bears on, spec nodes
//! the tree holds, which a read names with their labels; an agent works one task at a time, while
//! subagents work theirs in parallel, each asking in its task's stage; a decision says who took
//! it; and a read gives each cycle's figures and the Assembly's.

mod reviews;

use serde_json::{Value, json};

use super::specify::{SHARE, STORE_A_SHELF, STORE_A_SHELF_KEY};
use super::{
    ASK_AT_ORDER, answering, approve, assembly, building, commit, gated, planned, specified,
    specifying, started, started_with, work,
};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::events::{event, post};
use crate::common::yard::{Yard, block, document, wait};

/// A commit made at Build.
const BUILT: &str = "d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";

/// The Requirement of the Reading List labeled RQ-2.
const RQ_2: &str = "00000000-0000-4000-8000-00000000002b";
/// A key no node or decision of the Reading List carries.
const NOWHERE: &str = "01a2fc00-0000-7000-8000-000000000001";

/// The task `id` at Intent in the state `state`, serving `serves`.
fn task(id: &str, state: &str, serves: &[&str]) -> String {
    json!([{"id": id, "kind": "task", "stage": "order", "title": id, "state": state,
            "serves": serves}])
    .to_string()
}

/// The decision `id` at Intent taken by `taker`, with `more` fields.
fn decision(id: &str, taker: &str, more: &Value) -> String {
    let mut decision = json!({"id": id, "kind": "decision", "stage": "order", "title": id,
                              "consequence": "So it is.", "takenBy": taker});
    for (name, value) in more.as_object().unwrap() {
        decision[name] = value.clone();
    }
    json!([decision]).to_string()
}

/// The messages of a refused document's errors.
fn errors(refused: &Value) -> Vec<String> {
    refused["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

/// Who took the decision `id`, as session `s1`'s read gives it.
fn taken_by(yard: &Yard, id: &str) -> Value {
    block(&yard.read("s1", &[]), id)["version"]["body"]["takenBy"].clone()
}

#[test]
fn a_task_naming_a_node_the_tree_does_not_hold_is_refused_naming_the_key() {
    let yard = started_with(Yard::with_spec());
    let before = snapshot(&yard.scratch.0.join(".yard"));
    let refused = yard.write("s1", &task("t1", "open", &[RQ_2, NOWHERE]), &[]);
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let errors = errors(&refused);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("field `serves`"), "{}", errors[0]);
    assert!(errors[0].contains(NOWHERE), "{}", errors[0]);
    assert_eq!(snapshot(&yard.scratch.0.join(".yard")), before);
}

#[test]
fn a_decision_naming_a_node_the_tree_does_not_hold_is_refused_naming_the_key() {
    let yard = started_with(Yard::with_spec());
    let more = json!({"bearsOn": [NOWHERE]});
    let refused = yard.write("s1", &decision("d1", "agent", &more), &[]);
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let errors = errors(&refused);
    assert!(errors[0].contains("field `bearsOn`"), "{}", errors[0]);
    assert!(errors[0].contains(NOWHERE), "{}", errors[0]);
}

#[test]
fn a_read_gives_each_node_a_task_serves_with_its_label() {
    let yard = started_with(Yard::with_spec());
    let written = yard.write("s1", &task("t1", "open", &[RQ_2]), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let assembly = assembly(&yard);
    let nodes = assembly["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 1, "{assembly}");
    assert_eq!(nodes[0]["key"], RQ_2, "{assembly}");
    assert_eq!(nodes[0]["label"], "RQ-2", "{assembly}");
    assert!(nodes[0]["name"].is_string(), "{assembly}");
}

#[test]
fn a_read_gives_each_version_of_a_task_the_cycle_it_records() {
    let yard = started_with(Yard::with_spec());
    yard.write("s1", &task("t1", "open", &[RQ_2]), &[]);
    yard.write("s1", &task("t1", "active", &[RQ_2]), &[]);
    let read = yard.read("s1", &["--versions"]);
    let cycle = &read["yardLog"]["assembly"]["cycle"];
    let versions = block(&read, "t1")["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2, "{read}");
    assert!(
        versions.iter().all(|version| &version["cycle"] == cycle),
        "{read}"
    );
}

/// Runs `loft yard <command>` with `args` as session `s1`'s main agent, and with `batch` where the
/// command takes one, which is refused and changes no file: its errors' messages.
fn refused(yard: &Yard, command: &str, args: &[&str], batch: Option<&str>) -> Vec<String> {
    let before = snapshot(&yard.scratch.0.join(".yard"));
    let args = [&[command, "--session", "s1"], args].concat();
    let output = match batch {
        Some(batch) => yard.run_with(&args, batch),
        None => yard.run(&args),
    };
    assert_eq!(output.status.code(), Some(1), "{args:?} {batch:?}");
    assert_eq!(snapshot(&yard.scratch.0.join(".yard")), before);
    errors(&document(command, &output))
}

#[test]
fn a_task_of_build_and_an_agent_s_decision_are_refused_without_the_nodes_they_stand_on() {
    let yard = building(Yard::with_spec());
    let bare = json!([{"id": "shelf", "kind": "task", "stage": "build", "title": "Share it"}]);
    let messages = refused(&yard, "write", &[], Some(&bare.to_string()));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].contains("block `shelf`, field `serves`: is required"),
        "{messages:?}"
    );
    let alone = json!([{"id": "d1", "kind": "decision", "stage": "build", "title": "Use a link",
                        "consequence": "No accounts.", "takenBy": "agent"}]);
    let messages = refused(&yard, "write", &[], Some(&alone.to_string()));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].contains("block `d1`, field `bearsOn`: is required"),
        "{messages:?}"
    );
}

#[test]
fn the_plan_sent_with_no_task_to_carry_it_out_is_refused() {
    let yard = building(Yard::with_spec());
    let plan = json!([{"id": "plan", "kind": "plan", "stage": "build", "title": "Plan",
                       "markdown": "1. Share it.", "gate": "plan-approved"}]);
    let messages = refused(&yard, "write", &["--send"], Some(&plan.to_string()));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].contains("the plan is sent with its tasks"),
        "{messages:?}"
    );
}

#[test]
fn a_task_of_an_assembly_is_dropped_with_its_reason_by_either_command_and_a_read_gives_it() {
    let yard = planned(Yard::with_spec());
    let written = json!([work("dropped")]).to_string();
    for (command, args, batch) in [
        ("write", &[][..], Some(written.as_str())),
        ("task", &["work", "--state", "dropped"], None),
    ] {
        let messages = refused(&yard, command, args, batch);
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(
            messages[0].contains("block `work`, field `reason`: is required"),
            "{messages:?}"
        );
    }
    let change = ["task", "work", "--session", "s1", "--state", "dropped"];
    let why = ["--reason", "The library shares it."];
    let changed = document("task", &yard.run(&[&change[..], &why].concat()));
    assert_eq!(changed["outcome"], "changed", "{changed}");
    let read = yard.read("s1", &[]);
    let body = &block(&read, "work")["version"]["body"];
    assert_eq!(body["state"], "dropped", "{body}");
    assert_eq!(body["reason"], "The library shares it.", "{body}");
}

#[test]
fn a_task_made_done_by_loft_yard_task_records_the_branch_s_head() {
    let mut yard = planned(Yard::with_spec());
    commit(&mut yard, BUILT, 1_700_000_100, "Share it", "src/share.rs");
    let done = ["task", "work", "--session", "s1", "--state", "done"];
    let changed = document("task", &yard.run(&done));
    assert_eq!(changed["outcome"], "changed", "{changed}");
    let read = yard.read("s1", &[]);
    assert_eq!(
        block(&read, "work")["version"]["body"]["commit"],
        BUILT,
        "{read}"
    );
}

#[test]
fn a_task_mirrored_from_the_agent_s_own_list_needs_no_node_and_no_reason_and_drops_no_planned_task()
{
    let yard = planned(Yard::with_spec());
    for state in ["open", "dropped"] {
        let own = json!([{"id": "own", "kind": "task", "stage": "build", "title": "My own step",
                          "state": state}]);
        let written = yard.write("s1", &own.to_string(), &["--mirror"]);
        assert_eq!(written["outcome"], "written", "{written}");
    }
    let drop = [
        "task",
        "work",
        "--session",
        "s1",
        "--state",
        "dropped",
        "--mirror",
    ];
    let kept = document("task", &yard.run(&drop));
    assert_eq!(kept["outcome"], "unchanged", "{kept}");
    assert_eq!(kept["state"], "open", "{kept}");
}

#[test]
fn an_agent_making_a_second_task_active_is_refused_naming_its_active_task_and_no_file_is_changed() {
    let yard = started();
    let written = yard.write("s1", &task("t1", "active", &[]), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let before = snapshot(&yard.scratch.0.join(".yard"));
    let refused = yard.write("s1", &task("t2", "active", &[]), &[]);
    assert_eq!(refused["outcome"], "refused", "{refused}");
    assert!(errors(&refused)[0].contains("`t1`"), "{refused}");
    assert_eq!(snapshot(&yard.scratch.0.join(".yard")), before);
}

#[test]
fn a_subagent_s_active_task_does_not_hold_back_its_main_agent() {
    let yard = started();
    let sub = ["--agent", "a1", "--agent-type", "Explore"];
    let written = yard.write("s1", &task("t1", "active", &[]), &sub);
    assert_eq!(written["outcome"], "written", "{written}");
    let written = yard.write("s1", &task("t2", "active", &[]), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// The arguments of subagent `agent` of session `s1`.
fn subagent(agent: &str) -> [&str; 4] {
    ["--agent", agent, "--agent-type", "builder"]
}

/// The task `id` of the stage `build` in the state `state`, assigned to subagent `agent`.
fn assigned(id: &str, state: &str, agent: &str) -> Value {
    json!({"id": id, "kind": "task", "stage": "build", "title": id, "state": state,
           "serves": [RQ_2],
           "assignee": {"host": "claude-code", "session": "s1", "agent": agent,
                        "agentType": "builder"}})
}

/// A question `id` of the stage `stage`.
fn question(id: &str, stage: &str) -> Value {
    json!({"id": id, "kind": "question", "stage": stage, "prompt": "Which wood?",
           "header": "Wood", "options": [{"label": "Oak"}, {"label": "Pine"}]})
}

#[test]
fn subagents_work_build_s_tasks_in_parallel_and_one_asks_in_the_build_stage_while_the_other_goes_on()
 {
    let yard = planned(Yard::with_spec());
    let open = json!([
        assigned("shelf", "open", "a1"),
        assigned("lamp", "open", "a2")
    ]);
    assert_eq!(
        yard.write("s1", &open.to_string(), &[])["outcome"],
        "written"
    );
    for (task, agent) in [("shelf", "a1"), ("lamp", "a2")] {
        let claimed = json!([assigned(task, "active", agent)]).to_string();
        let written = yard.write("s1", &claimed, &subagent(agent));
        assert_eq!(written["outcome"], "written", "{written}");
    }
    let briefed = yard.read("s1", &[&["--context"][..], &subagent("a1")].concat());
    assert_eq!(briefed["context"]["stage"]["id"], "build", "{briefed}");
    let asked = json!([question("wood", "build")]).to_string();
    let sent = yard.write("s1", &asked, &[&["--send"][..], &subagent("a1")].concat());
    assert_eq!(sent["outcome"], "written", "{sent}");
    let done = json!([assigned("lamp", "done", "a2")]).to_string();
    let written = yard.write("s1", &done, &subagent("a2"));
    assert_eq!(written["outcome"], "written", "{written}");
    let read = yard.read("s1", &[]);
    let stages: Vec<&Value> = read["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stage| &stage["id"])
        .collect();
    assert_eq!(
        stages,
        ["order", "specify", "build", "qa", "ship"],
        "{read}"
    );
    assert_eq!(
        block(&read, "wood")["stage"],
        block(&read, "build")["key"],
        "{read}"
    );
    assert_eq!(assembly(&yard)["station"], "build");
}

#[test]
fn a_stage_opened_for_an_agent_with_no_working_stage_belongs_to_the_station_of_the_assembly_s_cycle()
 {
    let yard = planned(Yard::with_spec());
    let opened = json!([
        {"id": "asked-call", "kind": "stage", "title": "Asked in the session", "status": "active",
         "station": "build", "after": "build"},
        question("wood", "asked-call")
    ]);
    let sent = yard.write("s2", &opened.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let asked = block(&yard.read("s1", &[]), "asked-call").clone();
    assert_eq!(asked["version"]["body"]["station"], "build", "{asked}");
    assert_eq!(asked["owner"]["session"], "s2", "{asked}");
}

#[test]
fn a_decision_written_as_the_agent_s_records_the_model_its_session_s_events_last_gave_for_it() {
    let yard = started();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let request = |second: u32, model: &str, agent: Option<Value>| {
        let mut more = json!({"model": model, "tokens": {"input": 1, "output": 1}});
        if let Some(agent) = agent {
            more["agent"] = agent;
        }
        event(&yard, "request", second, &more)
    };
    post(
        &served,
        &[
            request(1, "claude-sonnet-5-5", None),
            request(2, "claude-opus-5-5", None),
            request(
                3,
                "claude-haiku-5-5",
                Some(json!({"id": "a1", "type": "Explore"})),
            ),
        ],
    );
    let written = yard.write("s1", &decision("d1", "agent", &json!({})), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let taken = taken_by(&yard, "d1");
    assert_eq!(taken["session"], "s1", "{taken}");
    assert_eq!(taken["model"], "claude-opus-5-5", "{taken}");
}

#[test]
fn a_decision_names_the_person_who_answered_its_question_else_the_person_behind_the_session() {
    let mut yard = started();
    yard.write("s1", ASK_AT_ORDER, &["--send"]);
    let answers = json!([{"block": "q1", "labels": ["Top"]}]).to_string();
    assert_eq!(yard.answer("s1", &answers)["outcome"], "answered");
    yard.git = (yard.git.clone())
        .with_config("user.name", "Bea Writer")
        .with_config("user.email", "bea@example.com");
    let settles = decision("d1", "person", &json!({"question": "q1"}));
    assert_eq!(yard.write("s1", &settles, &[])["outcome"], "written");
    let alone = decision("d2", "person", &json!({}));
    assert_eq!(yard.write("s1", &alone, &[])["outcome"], "written");
    assert_eq!(taken_by(&yard, "d1")["name"], "Ada Reader");
    assert_eq!(taken_by(&yard, "d2")["name"], "Bea Writer");
    assert_eq!(taken_by(&yard, "d2")["email"], "bea@example.com");
}

#[test]
fn a_read_gives_each_cycle_s_figures_and_the_assembly_s_decisions_by_who_took_them() {
    let yard = started();
    yard.write("s1", &decision("d1", "agent", &json!({})), &[]);
    yard.write("s1", &decision("d2", "person", &json!({})), &[]);
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    approve(&yard, "intent");
    let assembly = assembly(&yard);
    let order = &assembly["cycles"][0];
    assert_eq!(order["station"], "order");
    assert_eq!(order["decisions"], json!({"person": 1, "agent": 1}));
    assert_eq!(
        order["people"],
        json!([{"name": "Ada Reader", "email": "ada@example.com"}])
    );
    for figure in ["atWork", "waiting", "paused", "revisions"] {
        assert!(order[figure].is_u64(), "{figure}: {order}");
    }
    let figures = &assembly["figures"];
    assert_eq!(figures["cycles"], 2);
    assert_eq!(figures["decisions"], json!({"person": 1, "agent": 1}));
    assert_eq!(figures["stations"][0]["station"], "order");
    assert_eq!(figures["stations"][0]["cycles"], 1);
    assert_eq!(figures["stations"][1]["cycles"], 1);
    assert_eq!(figures["stations"][2]["cycles"], 0);
    assert_eq!(figures["returns"], json!([]));
}

#[test]
fn the_figures_give_each_return_and_each_approved_spec_diff_with_what_it_grew_by() {
    let yard = specifying(Yard::with_spec());
    yard.scratch.edit(
        SHARE,
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    let back = ["assembly", "back", "--session", "s1", "--to", "specify"];
    let output = yard.run(&[&back[..], &["--reason", "Retire the shelf file."]].concat());
    assert!(output.status.success());
    yard.scratch
        .edit(STORE_A_SHELF, "  kind: accepted\n", "  kind: retired\n");
    yard.scratch.edit(
        STORE_A_SHELF,
        "  outcome: \"One JSON file per shelf.\"\n",
        "  outcome: \"One JSON file per shelf.\"\n  rationale: \"Shelves move to a database.\"\n",
    );
    // The approval keeps its place, so the new view goes before it, right after the first.
    let again = json!([
        {"id": "view-again", "kind": "loft", "stage": "specify", "view": "spec-change",
         "after": "view"},
        answering("spec")
    ]);
    let sent = yard.write("s1", &again.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    let assembly = assembly(&yard);
    let figures = &assembly["figures"];
    let returns = figures["returns"].as_array().unwrap();
    assert_eq!(returns.len(), 1, "{figures}");
    assert_eq!(
        (&returns[0]["from"], &returns[0]["to"]),
        (&json!("build"), &json!("specify"))
    );
    let diffs = figures["specDiffs"].as_array().unwrap();
    assert_eq!(diffs.len(), 2, "{figures}");
    assert_eq!(
        diffs[0]["counts"],
        json!([{"kind": "criterion", "added": 0, "changed": 1, "removed": 0}])
    );
    assert!(diffs[0].get("grew").is_none(), "{figures}");
    let grew: Vec<&Value> = (diffs[1]["grew"].as_array().unwrap().iter())
        .map(|node| &node["key"])
        .collect();
    assert_eq!(grew, [&json!(STORE_A_SHELF_KEY)], "{figures}");
    assert_eq!(figures["stations"][1]["cycles"], 2, "{figures}");
}

/// Writes `batch` as session `s1`'s main agent and sends it, and gives what its wait returns, held
/// to the wait's schema, once the person gave `answer`.
fn waited(yard: &Yard, batch: &str, answer: &Value) -> Value {
    let sent = yard.write("s1", batch, &["--send"]);
    let submission = sent["submission"].as_str().expect("a submission");
    yard.answer("s1", &json!([answer]).to_string());
    let (code, waited) = wait(yard, "s1", submission, &[]);
    assert_eq!(code, Some(0), "{waited}");
    waited["blocks"][0].clone()
}

#[test]
fn a_wait_gives_each_block_of_an_assembly_with_the_fields_its_line_added() {
    let yard = started_with(Yard::with_spec());
    let (approved, intent) = (
        |id: &str| json!({"block": id, "verdict": "approved"}),
        gated("intent", "order", "intent-agreed"),
    );
    let agreed = waited(&yard, &intent, &approved("intent"));
    assert_eq!(agreed["version"]["body"]["aims"][0]["number"], 1);

    let yard = specifying(Yard::with_spec());
    let back = json!({"block": "spec", "verdict": "rejected", "reason": "No.", "station": "order"});
    let returned = waited(&yard, &specified("view", "spec"), &back);
    assert_eq!(returned["version"]["body"]["answers"][0]["to"], 1);
    assert_eq!(returned["outcome"]["station"], "order");

    let yard = building(Yard::with_spec());
    let plan = waited(
        &yard,
        &gated("plan", "build", "plan-approved"),
        &approved("plan"),
    );
    assert_eq!(plan["version"]["body"]["gate"], "plan-approved");
}
