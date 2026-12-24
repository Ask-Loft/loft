//! How the recorded test markers affect QA's proof and the Ship brief.

use serde_json::json;

use super::super::station_briefs;
use super::{
    CRITERION, TEST, Yard, approve, assembly, at_qa, block, check, gated, judged, moving, proved,
    renamed,
};
use crate::common::remote::interfaces::{ANSWER, LOOKUP, add_lookup};

#[test]
fn a_passing_check_cannot_prove_a_criterion_with_only_on_demand_tests() {
    let yard = at_qa();
    renamed(&yard, "An edit made through the link is refused at once.");
    let command = "cargo nextest run --run-ignored all";
    let stage =
        json!([{"id":"qa","kind":"stage","title":"qa","status":"active","checks":[command]}]);
    yard.write("s1", &stage.to_string(), &[]);
    super::checks::check(&yard, command, "0");
    let file = yard.scratch.0.join("tests/share.rs");
    std::fs::write(&file, format!("#[ignore = \"live\"]\n{TEST}")).unwrap();
    let accepted = yard.loft(&["reconcile", "--accept", CRITERION]);
    assert_eq!(accepted["tests"][0]["located"], true);
    assert!(accepted["tests"][0].get("onDemand").is_none());
    proved(&yard, "proof");
    std::fs::write(file, TEST).unwrap();
    let proof = &assembly(&yard)["qa"]["proof"];
    assert_eq!(proof["passes"], false, "{proof}");
    assert_eq!(judged(&yard), json!([[], false]));
    assert_eq!(proof["criteria"][0]["tests"][0]["onDemand"], true);
    let read = yard.read("s1", &["--reports"]);
    let report = &block(&read, "proof")["version"]["body"]["report"];
    let criteria = report["features"][0]["criteria"].as_array().unwrap();
    assert!(criteria.iter().any(|c| c["tests"][0]["onDemand"] == true));
    let brief = ship_brief(&yard);
    assert!(
        brief.contains("does not pass (all marked on demand, 1 total, no individual results)"),
        "{brief}"
    );
}

#[test]
fn an_interface_criterion_with_only_on_demand_tests_stays_unproven() {
    let yard = at_qa();
    renamed(&yard, "An edit made through the link is refused at once.");
    add_lookup(&yard.scratch);
    std::fs::write(
        yard.scratch.0.join("tests/lookup.rs"),
        "#[test] #[ignore] fn matches_title() {}\n",
    )
    .unwrap();
    let trace = yard.scratch.0.join("loft.trace.yaml");
    let links = std::fs::read_to_string(&trace).unwrap();
    let lookup = format!(
        "  - node: {ANSWER}\n    tests:\n      - file: \"tests/lookup.rs\"\n        name: \"matches_title\"\n"
    );
    std::fs::write(trace, links + &lookup).unwrap();
    let accepted = yard.loft(&["reconcile", "--accept", ANSWER]);
    assert_eq!(accepted["accepted"], json!([ANSWER]), "{accepted}");
    check(&yard, "0");
    proved(&yard, "proof");

    let read = yard.read("s1", &["--reports"]);
    let report = &block(&read, "proof")["version"]["body"]["report"];
    let recorded = &report["interfaces"][0]["criteria"][0];
    assert_eq!(recorded["key"], ANSWER);
    assert_eq!(recorded["tests"][0]["onDemand"], true);
    let proof = &read["yardLog"]["assembly"]["qa"]["proof"];
    let criteria = proof["criteria"].as_array().unwrap();
    assert_eq!(criteria.len(), 2);
    assert!(criteria[0]["feature"].is_string());
    assert!(criteria[0].get("interface").is_none());
    assert_eq!(criteria[0]["passes"], true);
    let answer = &criteria[1];
    assert_eq!(answer["key"], ANSWER);
    assert_eq!(answer["interface"], LOOKUP);
    assert!(answer.get("feature").is_none());
    assert_eq!(answer["rules"], json!([]));
    assert_eq!(answer["tests"], recorded["tests"]);
    assert_eq!(answer["passes"], false, "{answer}");
    assert_eq!(proof["passes"], false);
    let brief = ship_brief(&yard);
    assert!(
        brief.lines().any(|line| line.contains(ANSWER)
            && line
                .contains("does not pass (all marked on demand, 1 total, no individual results)")),
        "{brief}"
    );
}

fn ship_brief(yard: &Yard) -> String {
    let request = gated("ship-request", "ship", "ship-approved");
    yard.write("s1", &request, &["--send"]);
    approve(yard, "ship-request");
    yard.write("s1", &moving("qa", "ship"), &[]);
    station_briefs::text_at(yard, "ship")
}

#[test]
fn a_mix_of_on_demand_and_ordinary_tests_can_prove_a_criterion() {
    let yard = at_qa();
    renamed(&yard, "An edit made through the link is refused at once.");
    check(&yard, "0");
    let file = yard.scratch.0.join("tests/share.rs");
    std::fs::write(
        &file,
        format!("{TEST}mod other {{ #[ignore] {TEST} }}\n#[ignore] fn live() {{}}"),
    )
    .unwrap();
    let trace = yard.scratch.0.join("loft.trace.yaml");
    let links = std::fs::read_to_string(&trace).unwrap();
    std::fs::write(
        trace,
        format!("{links}      - file: \"tests/share.rs\"\n        name: \"live\"\n"),
    )
    .unwrap();
    yard.loft(&["reconcile", "--accept", CRITERION]);
    proved(&yard, "proof");
    let proof = &assembly(&yard)["qa"]["proof"];
    let tests = &proof["criteria"][0]["tests"];
    assert_eq!(tests[0]["locations"].as_array().unwrap().len(), 2);
    assert!(tests[0].get("onDemand").is_none());
    assert_eq!(tests[1]["onDemand"], true);
    assert_eq!(proof["passes"], true, "{proof}");
    let brief = ship_brief(&yard);
    assert!(
        brief.contains("passes (1 of 2 tests marked on demand)"),
        "{brief}"
    );
}

#[test]
fn an_older_view_without_skip_markers_keeps_its_verdict_when_the_source_changes() {
    let yard = at_qa();
    renamed(&yard, "An edit made through the link is refused at once.");
    check(&yard, "0");
    proved(&yard, "proof");
    std::fs::write(
        yard.scratch.0.join("tests/share.rs"),
        format!("#[ignore]\n{TEST}"),
    )
    .unwrap();
    let proof = &assembly(&yard)["qa"]["proof"];
    assert!(proof["criteria"][0]["tests"][0].get("onDemand").is_none());
    assert_eq!(proof["passes"], true, "{proof}");
}
