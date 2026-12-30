//! Sending an Assembly back through the commands: `loft yard assembly back`, which an agent runs
//! for the person in the chat, and a rejection in the terminal or on the page that names an
//! earlier station. Each is a return the agent's next read gives; one that names no earlier
//! station, or gives no reason, is refused and changes no file.

use std::process::Output;

use serde_json::{Value, json};

use super::{approved_to_ship, building, pr};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::{PRODUCT, denied, hook, kinds, running};
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{
    approve, assembly, checked, gate_states, gated, moving, proved, specified, started, work,
};

/// Runs `loft yard assembly back` as session `s1`'s main agent with `args`.
fn back(yard: &Yard, args: &[&str]) -> (Output, Value) {
    let mut all = vec!["assembly", "back", "--session", "s1"];
    all.extend_from_slice(args);
    let output = yard.run(&all);
    let document = document("assembly-back", &output);
    (output, document)
}

#[test]
fn the_person_s_return_in_the_chat_is_recorded_for_them_with_the_agent_and_the_terminal() {
    let yard = building();
    let (output, returned) = back(
        &yard,
        &["--to", "specify", "--reason", "Sizes are missing."],
    );
    assert!(output.status.success(), "{returned}");
    assert_eq!(returned["outcome"], "returned");
    assert_eq!(returned["return"]["from"], "build");
    assert_eq!(returned["return"]["to"], "specify");
    let assembly = assembly(&yard);
    let ret = &assembly["returns"][0];
    assert_eq!(ret["returned"]["act"]["by"]["name"], "Ada Reader", "{ret}");
    assert_eq!(ret["returned"]["act"]["by"]["email"], "ada@example.com");
    assert_eq!(ret["returned"]["channel"], "terminal");
    assert_eq!(ret["returned"]["recordedBy"]["session"], "s1", "{ret}");
    assert_eq!(ret["key"], returned["return"]["key"]);
}

#[test]
fn the_agent_s_next_read_gives_the_station_it_was_sent_back_to_and_the_reason() {
    let yard = building();
    back(&yard, &["--to", "order", "--reason", "The intent changed."]);
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "order");
    assert_eq!(assembly["returns"][0]["reason"], "The intent changed.");
    let ended = assembly["cycles"].as_array().unwrap()[2]["end"].clone();
    assert_eq!(ended["how"], "returned", "{ended}");
    let unpassed: Vec<String> = gate_states(&assembly)
        .into_iter()
        .map(|(_, state)| state)
        .collect();
    assert!(
        unpassed.iter().all(|state| state != "passed"),
        "{unpassed:?}"
    );
}

#[test]
fn after_a_return_to_specify_the_spec_diff_is_the_latest_view_there_until_the_spec_is_approved_again()
 {
    let yard = building();
    assert_eq!(assembly(&yard)["specDiff"]["pinned"], true);
    back(
        &yard,
        &["--to", "specify", "--reason", "Sizes are missing."],
    );
    assert_eq!(assembly(&yard)["specDiff"]["pinned"], false);
    let sent = yard.write("s1", &specified("second-view", "second-spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let shown = assembly(&yard)["specDiff"].clone();
    assert_eq!(shown["id"], "second-view", "{shown}");
    assert_eq!(shown["pinned"], false, "{shown}");
    approve(&yard, "second-spec");
    let pinned = assembly(&yard)["specDiff"].clone();
    assert_eq!(pinned["id"], "second-view", "{pinned}");
    assert_eq!(pinned["pinned"], true, "{pinned}");
}

#[test]
fn a_return_to_no_station_before_the_assembly_s_or_with_no_reason_is_refused_and_changes_nothing() {
    let yard = building();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = back(&yard, &["--to", "qa", "--reason", "Why not."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "station", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("`order`, `specify`"), "{message}");
    let (output, refused) = back(&yard, &["--to", "specify"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "reason", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_return_while_a_question_waits_on_the_person_is_refused_naming_it_and_changes_nothing() {
    let yard = building();
    let question = json!([{"id": "q", "kind": "question", "stage": "build",
        "prompt": "Which shelf?", "header": "Shelf",
        "options": [{"label": "Top"}, {"label": "Bottom"}]}]);
    let sent = yard.write("s1", &question.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = back(
        &yard,
        &["--to", "specify", "--reason", "Sizes are missing."],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "waiting", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("`q`"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_withdrawal_of_what_waits_sends_the_assembly_back_as_the_person_s_rejection_asked() {
    let yard = building();
    let plan = gated("plan", "build", "plan-approved");
    yard.write("s1", &plan, &["--send"]);
    let question = json!([{"id": "q", "kind": "question", "stage": "build",
        "prompt": "Which shelf?", "header": "Shelf",
        "options": [{"label": "Top"}, {"label": "Bottom"}]}]);
    let sent = yard.write("s1", &question.to_string(), &["--send"]);
    let submission = sent["submission"].as_str().unwrap();
    let answers = json!([{"block": "plan", "verdict": "rejected", "reason": "The spec is wrong.",
        "station": "specify"}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    assert_eq!(assembly(&yard)["station"], "build");
    let withdrawn = yard.run(&["withdraw", "--session", "s1", "--submission", submission]);
    assert!(withdrawn.status.success());
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "specify");
    let ret = &assembly["returns"][0];
    assert_eq!(ret["reason"], "The spec is wrong.");
    assert_eq!(
        ret["returned"]["act"]["by"]["email"], "ada@example.com",
        "{ret}"
    );
    assert_eq!(ret["returned"]["recordedBy"]["session"], "s1", "{ret}");
}

#[test]
fn a_plain_yard_log_is_not_sent_back() {
    let yard = Yard::new();
    yard.write(
        "s1",
        r#"[{"id": "s", "kind": "stage", "title": "S", "status": "active"}]"#,
        &[],
    );
    let (output, refused) = back(&yard, &["--to", "order", "--reason", "Why."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "plain", "{refused}");
}

#[test]
fn a_rejection_in_the_terminal_that_names_an_earlier_station_sends_the_assembly_back() {
    let yard = started();
    yard.write(
        "s1",
        &gated("intent", "order", "intent-agreed"),
        &["--send"],
    );
    approve(&yard, "intent");
    let sent = yard.write(
        "s1",
        &json!([{"id": "q", "kind": "plan", "stage": "specify", "title": "Q",
                 "markdown": "Is the scope right?"}])
        .to_string(),
        &["--send"],
    );
    assert_eq!(sent["outcome"], "written", "{sent}");
    let answers = json!([{"block": "q", "verdict": "rejected", "reason": "Scope it again.",
        "station": "order"}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "order");
    assert_eq!(assembly["returns"][0]["reason"], "Scope it again.");
    assert_eq!(assembly["returns"][0]["returned"]["channel"], "terminal");
}

#[test]
fn a_return_while_the_pull_request_is_open_unpasses_ship_approved_and_keeps_the_pull_request() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    let first = block(&yard.read("s1", &[]), "ship-request")["key"].clone();
    let (output, returned) = back(&yard, &["--to", "qa", "--reason", "Review found a gap."]);
    assert!(output.status.success(), "{returned}");
    let assembly = assembly(&yard);
    let ship = gate_states(&assembly)
        .into_iter()
        .find(|(gate, _)| gate == "ship-approved")
        .unwrap();
    assert_ne!(ship.1, "passed", "{assembly}");
    let pulls = assembly["pulls"].as_array().unwrap();
    assert_eq!(pulls.len(), 1, "{assembly}");
    assert_eq!(pulls[0]["request"], first);
    // The next ship request, once approved, is the one the same pull request serves. It waits for
    // the check to pass again in this visit to QA.
    let moved = yard.write("s1", &moving("ship", "qa"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    checked(&yard);
    proved(&yard, "proof-again");
    let again = gated("ship-again", "ship", "ship-approved");
    let sent = yard.write("s1", &again, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "ship-again");
    let (output, recorded) = pr(&yard, "open", &[]);
    assert!(output.status.success(), "{recorded}");
    let next = block(&yard.read("s1", &[]), "ship-again")["key"].clone();
    assert_eq!(recorded["pull"]["request"], next, "{recorded}");
}

#[test]
fn an_assembly_sent_back_with_its_pull_request_open_ships_once_the_forge_merged_it() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    let request = block(&yard.read("s1", &[]), "ship-request")["key"].clone();
    let (output, returned) = back(&yard, &["--to", "build", "--reason", "Review found a gap."]);
    assert!(output.status.success(), "{returned}");
    let (output, refused) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "gate", "{refused}");
    let (output, shipped) = pr(&yard, "merged", &["--merge-commit", "m1m1m1m"]);
    assert!(output.status.success(), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    assert_eq!(shipped["pull"]["request"], request, "{shipped}");
    let assembly = assembly(&yard);
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert_eq!(assembly["merged"]["commit"], "m1m1m1m", "{assembly}");
    // A command run again after its answer was lost records nothing, and says why.
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = pr(&yard, "merged", &["--merge-commit", "m1m1m1m"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "shipped", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_rejection_on_the_page_that_names_an_earlier_station_sends_the_assembly_back() {
    let yard = building();
    let plan = gated("plan", "build", "plan-approved");
    yard.write("s1", &plan, &["--send"]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let answers = json!({
        "tree": tree,
        "branch": yard.read("s1", &[])["branch"],
        "answers": [{ "block": "plan", "verdict": "rejected", "reason": "The spec is wrong.",
                      "station": "specify" }],
    });
    let answered = served.post_as_page("/api/answer", &answers);
    assert_eq!(answered.status, 200, "{}", answered.json());
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "specify");
    let ret = &assembly["returns"][0];
    assert_eq!(ret["returned"]["channel"], "page");
    assert_eq!(ret["reason"], "The spec is wrong.");
    assert_eq!(ret["rejections"].as_array().map(Vec::len), Some(1), "{ret}");
}

/// The reason the hook gives for denying session `s1`'s commit of `spec/`, with `spec/` changed
/// and a page server running; none where it lets the commit through.
fn commit_of_spec_denied(yard: &mut Yard) -> Option<String> {
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let _served = Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let document = hook(yard, &running(yard, "git commit -m spec"), None);
    denied(&document).map(str::to_owned)
}

#[test]
fn a_commit_of_spec_after_the_assembly_is_sent_back_to_specify_waits_for_a_new_approval_as_after_a_rejection()
 {
    let mut yard = building();
    let (output, returned) = back(
        &yard,
        &["--to", "specify", "--reason", "Sizes are missing."],
    );
    assert!(output.status.success(), "{returned}");
    let reason = commit_of_spec_denied(&mut yard).expect("the commit is denied");
    assert!(reason.contains("`spec-commit-before-gate`"), "{reason}");
    assert!(
        reason.contains("as the rejection or the return asks"),
        "{reason}"
    );
}

#[test]
fn a_plan_approved_before_a_return_to_specify_pre_approves_no_commit_of_spec() {
    let mut yard = building();
    let plan = json!([{"id": "plan", "kind": "plan", "stage": "build", "title": "plan",
        "markdown": "Agreed.", "gate": "plan-approved", "preapprovesSpecEdits": true},
        work("open")]);
    yard.write("s1", &plan.to_string(), &["--send"]);
    approve(&yard, "plan");
    let (output, returned) = back(
        &yard,
        &["--to", "specify", "--reason", "Sizes are missing."],
    );
    assert!(output.status.success(), "{returned}");
    let view = json!([{"id": "view-2", "kind": "loft", "stage": "specify", "view": "spec-change"}]);
    let written = yard.write("s1", &view.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let reason = commit_of_spec_denied(&mut yard).expect("the commit is denied");
    assert!(reason.contains("`spec-commit-before-gate`"), "{reason}");
}

#[test]
fn a_plan_approved_with_a_rejection_that_sends_the_assembly_back_moves_no_agent_out_of_plan() {
    for sent_back in [false, true] {
        let yard = building();
        let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
        let asked = json!([
            {"id": "plan", "kind": "plan", "stage": "build", "title": "plan",
             "markdown": "Agreed.", "gate": "plan-approved"},
            work("open"),
            {"id": "q", "kind": "approval", "stage": "build", "title": "Q", "markdown": "Q?"}
        ]);
        yard.write("s1", &asked.to_string(), &["--send"]);
        let mut answers = vec![json!({"block": "plan", "verdict": "approved"})];
        if sent_back {
            answers.push(json!({"block": "q", "verdict": "rejected",
                "reason": "The spec is wrong.", "station": "specify"}));
        }
        let answered = yard.answer("s1", &Value::Array(answers).to_string());
        assert_eq!(answered["outcome"], "answered", "{answered}");
        let approved = kinds(&yard).iter().any(|kind| kind == "plan.approved");
        assert_eq!(approved, !sent_back, "sent back: {sent_back}");
    }
}
