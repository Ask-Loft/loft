//! How the recorded test markers affect QA's proof and the Ship brief.

use serde_json::json;

use super::super::station_briefs;
use super::{
    CRITERION, TEST, Yard, approve, assembly, at_qa, block, check, gated, judged, moving, proved,
    renamed,
};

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
