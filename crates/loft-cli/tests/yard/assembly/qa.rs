//! QA through the commands: an issue is written with no options and read with QA and each
//! station before it; the person's answer naming an earlier station sends the Assembly there; the
//! ship request is refused while a check of QA has not passed in this visit to it or an issue is
//! open, and no file changes; and a read gives QA's checks, open issues and proof.

use serde_json::{Value, json};

use super::checks::ran;
use super::{CHECK, SERVED as CRITERION, approve, assembly, gated, moving, planned, proved, work};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block, document};

/// The Feature file that holds [`CRITERION`], which the branch changes.
const SHARE: &str = "products/reading-list/sharing/share-a-list.yaml";

/// A test that [`linked`] links to [`CRITERION`].
const TEST: &str = "#[test]\nfn an_edit_through_the_link_is_refused() {\n    assert!(true);\n}\n";

/// An Assembly at QA, its stage `qa` active for session `s1` and declaring [`CHECK`].
fn at_qa() -> Yard {
    let yard = planned(Yard::with_spec());
    let qa = json!([{"id": "build", "kind": "stage", "title": "build", "status": "done"},
                     {"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                      "checks": [CHECK]},
                     work("done")]);
    let written = yard.write("s1", &qa.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    assert_eq!(assembly(&yard)["station"], "qa");
    yard
}

/// A run of [`CHECK`] that ends with `exit`.
fn check(yard: &Yard, exit: &str) -> String {
    super::checks::check(yard, CHECK, exit)
}

/// Sends the issue `sag` of a review's finding.
fn raise(yard: &Yard) {
    let issue = json!([{"id": "sag", "kind": "question", "stage": "qa",
                        "prompt": "The shelf sags under ten books.", "header": "Issue",
                        "issue": {"review": "The shelf sags."}}]);
    let raised = yard.write("s1", &issue.to_string(), &["--send"]);
    assert_eq!(raised["outcome"], "written", "{raised}");
}

/// Sends the ship request, which is refused: gives its errors' messages.
fn refused_ship(yard: &Yard) -> Vec<String> {
    let before = snapshot(&yard.scratch.0);
    let request = gated("ship-request", "ship", "ship-approved");
    let output = yard.run_with(&["write", "--session", "s1", "--send"], &request);
    assert_eq!(output.status.code(), Some(1));
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let refused = document("write", &output);
    (refused["errors"].as_array().unwrap().iter())
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn an_issue_is_read_with_qa_and_each_station_before_it_and_its_answer_sends_the_assembly_there() {
    let yard = at_qa();
    raise(&yard);
    let read = yard.read("s1", &[]);
    let sag = block(&read, "sag");
    let labels: Vec<&Value> = (sag["version"]["body"]["options"].as_array().unwrap().iter())
        .map(|option| &option["label"])
        .collect();
    assert_eq!(labels, ["QA", "Build", "Specify", "Intent"]);
    let answers = json!([{"block": "sag", "labels": ["Build"]}]).to_string();
    let answered = yard.answer("s1", &answers);
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "build");
    let back = assembly["returns"].as_array().unwrap().last().unwrap();
    assert_eq!(back["from"], "qa");
    assert_eq!(back["to"], "build");
    assert_eq!(back["issues"], json!([sag["key"]]));
    assert_eq!(back["reason"], "The shelf sags under ten books.");
    assert_eq!(assembly["qa"]["openIssues"], json!([sag["key"]]));
}

#[test]
fn issues_answered_together_send_the_assembly_back_once_and_the_return_names_each() {
    let yard = at_qa();
    let issues = json!([{"id": "sag", "kind": "question", "stage": "qa",
                         "prompt": "The shelf sags under ten books.", "header": "Sag",
                         "issue": {"review": "The shelf sags."}},
                        {"id": "wobble", "kind": "question", "stage": "qa",
                         "prompt": "The legs wobble on a tiled floor.", "header": "Wobble",
                         "issue": {"review": "The legs wobble."}}]);
    let raised = yard.write("s1", &issues.to_string(), &["--send"]);
    assert_eq!(raised["outcome"], "written", "{raised}");
    let answers = json!([{"block": "sag", "labels": ["Build"]},
                         {"block": "wobble", "labels": ["Build"], "words": "Add felt pads."}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let read = yard.read("s1", &[]);
    let assembly = assembly(&yard);
    assert_eq!(assembly["station"], "build");
    let returns = assembly["returns"].as_array().unwrap();
    assert_eq!(returns.len(), 1, "{returns:?}");
    let keys = json!([block(&read, "sag")["key"], block(&read, "wobble")["key"]]);
    assert_eq!(returns[0]["issues"], keys);
    assert_eq!(
        returns[0]["reason"],
        "The shelf sags under ten books.\n\nThe legs wobble on a tiled floor.\n\nAdd felt pads."
    );
}

#[test]
fn the_ship_request_is_refused_while_a_check_has_not_passed_or_an_issue_is_open() {
    let yard = at_qa();
    check(&yard, "1");
    let messages = refused_ship(&yard);
    assert!(messages.iter().any(|m| m.contains(CHECK)), "{messages:?}");
    let passed = check(&yard, "0");
    let messages = refused_ship(&yard);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("`trace` view"), "{messages:?}");
    proved(&yard, "proof");
    raise(&yard);
    let messages = refused_ship(&yard);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("`sag`"), "{messages:?}");
    let fix = json!([{"id": "brace", "kind": "task", "stage": "qa", "title": "Brace the shelf",
                      "state": "done", "closes": "sag"}]);
    yard.write("s1", &fix.to_string(), &[]);
    let read = yard.read("s1", &[]);
    let closure = &block(&read, "sag")["closure"];
    assert_eq!(closure["by"], "task", "{closure}");
    assert_eq!(closure["task"], block(&read, "brace")["key"]);
    assert!(closure["commit"].is_string(), "{closure}");
    let qa = &read["yardLog"]["assembly"]["qa"];
    assert_eq!(
        qa["checks"],
        json!([{"check": CHECK, "run": passed, "passed": true}])
    );
    assert_eq!(qa["openIssues"], json!([]));
    let request = gated("ship-request", "ship", "ship-approved");
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
}

#[test]
fn the_ship_request_is_refused_while_qa_declares_no_check_though_build_declared_one() {
    let yard = planned(Yard::with_spec());
    let build = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                        "checks": [CHECK]}]);
    yard.write("s1", &build.to_string(), &[]);
    let moved = yard.write("s1", &moving("build", "qa"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    proved(&yard, "proof");
    let messages = refused_ship(&yard);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("declares no check"), "{messages:?}");
}

#[test]
fn a_check_whose_last_run_was_interrupted_holds_the_ship_request_back() {
    let yard = at_qa();
    check(&yard, "0");
    ran(&yard, &["--command", CHECK]);
    let messages = refused_ship(&yard);
    assert!(messages.iter().any(|m| m.contains(CHECK)), "{messages:?}");
}

/// Sends the Assembly of `yard`, at QA, back to Build, and brings it to QA again.
fn at_qa_again(yard: &Yard) {
    let back = ["assembly", "back", "--session", "s1", "--to", "build"];
    let returned = yard.run(&[&back[..], &["--reason", "Brace the shelf."]].concat());
    assert_eq!(document("assembly-back", &returned)["outcome"], "returned");
    let write = |batch: &str, flags: &[&str]| {
        let written = yard.write("s1", batch, flags);
        assert_eq!(written["outcome"], "written", "{written}");
    };
    write(&moving("qa", "build"), &[]);
    write(&gated("plan", "build", "plan-approved"), &["--send"]);
    approve(yard, "plan");
    write(&moving("build", "qa"), &[]);
}

#[test]
fn a_check_that_passed_in_an_earlier_visit_to_qa_holds_the_ship_request_back_until_it_passes_again()
{
    let yard = at_qa();
    let before = check(&yard, "0");
    proved(&yard, "proof");
    let passing = json!([{"check": CHECK, "run": before, "passed": true}]);
    assert_eq!(assembly(&yard)["qa"]["checks"], passing);

    at_qa_again(&yard);
    proved(&yard, "proof-2");
    let unrun = json!([{"check": CHECK, "passed": false}]);
    assert_eq!(assembly(&yard)["qa"]["checks"], unrun);
    let messages = refused_ship(&yard);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains(CHECK), "{messages:?}");
    assert!(messages[0].contains("in this visit to it"), "{messages:?}");

    let again = check(&yard, "0");
    let passing = json!([{"check": CHECK, "run": again, "passed": true}]);
    assert_eq!(assembly(&yard)["qa"]["checks"], passing);
    let request = gated("ship-request", "ship", "ship-approved");
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
}

/// Changes [`CRITERION`]'s name to `name` and links it to a test, reviewed against it.
fn linked(yard: &Yard, name: &str) {
    (yard.scratch).edit(SHARE, "An edit made through the link is refused.", name);
    let trace = format!(
        "format: loft-trace/2\nlinks:\n  - node: {CRITERION}\n    tests:\n      - file: \
         \"tests/share.rs\"\n        name: \"an_edit_through_the_link_is_refused\"\n"
    );
    std::fs::write(yard.scratch.0.join("loft.trace.yaml"), trace).unwrap();
    std::fs::create_dir_all(yard.scratch.0.join("tests")).unwrap();
    std::fs::write(yard.scratch.0.join("tests/share.rs"), TEST).unwrap();
    let accepted = yard.loft(&["reconcile", "--accept", CRITERION]);
    assert_eq!(accepted["accepted"], json!([CRITERION]), "{accepted}");
}

/// The rules reported of [`CRITERION`] in QA's proof, and whether it passes.
fn judged(yard: &Yard) -> Value {
    let proof = &assembly(yard)["qa"]["proof"];
    let criteria = proof["criteria"].as_array().unwrap();
    let held = (criteria.iter()).find(|criterion| criterion["key"] == CRITERION);
    let held = held.unwrap_or_else(|| panic!("{proof}"));
    json!([held["rules"], held["passes"]])
}

#[test]
fn a_literal_no_test_holds_is_given_of_a_criterion_that_passes_and_any_other_rule_holds_it_back() {
    let yard = at_qa();
    linked(
        &yard,
        "An edit made through the link is refused with `403`.",
    );
    check(&yard, "0");
    proved(&yard, "proof");
    assert_eq!(judged(&yard), json!([["TR-008"], true]));
    // The test changes after its review.
    let changed = TEST.replace("true", "1 == 1");
    std::fs::write(yard.scratch.0.join("tests/share.rs"), changed).unwrap();
    proved(&yard, "changed");
    assert_eq!(judged(&yard), json!([["TR-006", "TR-008"], false]));
}

#[test]
fn qa_s_proof_gives_each_criterion_of_its_trace_view_with_its_tests_and_whether_it_passes() {
    let yard = at_qa();
    let proof = &assembly(&yard)["qa"]["proof"];
    assert!(proof.get("view").is_none(), "{proof}");
    assert!(
        proof["note"].as_str().unwrap().contains("no `trace` view"),
        "{proof}"
    );
    linked(
        &yard,
        "An edit made through the link is refused, and the link says so.",
    );
    check(&yard, "0");
    proved(&yard, "proof");
    let read = yard.read("s1", &[]);
    let proof = &read["yardLog"]["assembly"]["qa"]["proof"];
    assert_eq!(proof["view"], block(&read, "proof")["key"], "{proof}");
    let criteria = proof["criteria"].as_array().unwrap();
    let linked = (criteria.iter())
        .find(|criterion| criterion["key"] == CRITERION)
        .unwrap_or_else(|| panic!("{proof}"));
    assert_eq!(
        linked["tests"][0]["name"],
        "an_edit_through_the_link_is_refused"
    );
    assert_eq!(linked["rules"], json!([]), "{linked}");
    assert_eq!(linked["passes"], true, "{linked}");
    for criterion in criteria {
        if criterion["tests"].as_array().unwrap().is_empty() {
            assert_eq!(criterion["passes"], false, "{criterion}");
        }
    }
    // A criterion of the Feature with no test linked keeps the proof from passing.
    assert_eq!(proof["passes"], false, "{proof}");
    check(&yard, "1");
    let proof = &assembly(&yard)["qa"]["proof"];
    assert!(
        (proof["criteria"].as_array().unwrap().iter()).all(|c| c["passes"] == false),
        "{proof}"
    );
}
