//! What a sub-assembly took from its main, as a read and the page server give it: its part of the
//! main's approved spec diff from its start, before it records a `spec-change` view, with the
//! person's approval of that spec diff and its answer numbered by the sub-assembly's own aims; each
//! criterion of the part with the tasks of the sub-assembly's Build that build it; and QA's proof of
//! the sub-assembly, which covers its part.

use serde_json::{Value, json};

use super::super::shipping::{self, AGENT, proved, read_in, written};
use super::super::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, ADDED, MAIN, SHARE_A_LIST, SUB, TWICE, at_once, main_planned,
    main_three_ways, path, read, start, sub_git, sub_started, untitled_gone, viewed, write_in,
};
use crate::common::Scratch;
use crate::common::served::{Served, log_at};
use crate::common::yard::block;

/// The Requirement of Add a book that holds the criterion [`ADDED`].
const RECORDED: &str = "00000000-0000-4000-8000-000000000028";

/// The keys of the entries of `list`.
fn keys(list: &Value) -> Vec<&str> {
    (list.as_array().unwrap().iter())
        .map(|entry| entry["key"].as_str().unwrap())
        .collect()
}

/// The main of [`main_planned`] and its sub-assembly Keep a shelf, started by its own agent,
/// [`AGENT`], and at Specify with no view recorded: the main's read and the sub-assembly's.
fn started() -> (Value, Value) {
    let yard = main_planned();
    let (sub, git) = shipping::sub_started(&yard);
    let given = read_in(&yard, &git, (&sub, AGENT));
    (yard.read("s1", &[]), given)
}

#[test]
fn a_read_of_a_sub_assembly_gives_its_part_of_the_main_s_approved_spec_diff_from_its_start() {
    let (main, given) = started();
    let assembly = &given["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "specify", "{assembly}");
    let diff = &assembly["specDiff"];
    assert_eq!(
        diff["view"],
        block(&main, "view")["key"],
        "the main's view: {diff}"
    );
    assert_eq!(
        diff["counts"],
        json!([{"kind": "criterion", "added": 0, "changed": 1, "removed": 0}]),
        "Share it's criterion is not its part: {diff}"
    );
    assert_eq!(keys(&diff["blastRadius"]["changed"]), [ADDED], "{diff}");
    let main_assembly = &main["yardLog"]["assembly"];
    assert_eq!(diff["stateRoot"], main_assembly["pins"][0]["stateRoot"]);
    assert_eq!(
        assembly["took"]["main"],
        json!({"key": main["yardLog"]["key"], "name": main_assembly["name"], "branch": MAIN})
    );
}

#[test]
fn a_read_of_a_sub_assembly_gives_the_person_s_approval_of_the_main_s_spec_diff_with_who_gave_it_and_when()
 {
    let (main, given) = started();
    let approval = &given["yardLog"]["assembly"]["took"]["approval"];
    let passed = &main["yardLog"]["assembly"]["gates"][1]["passed"];
    assert_eq!(approval["block"], block(&main, "spec")["key"], "{approval}");
    assert_eq!(approval["act"], passed["act"], "who gave it and when");
    assert_eq!(
        approval["act"]["by"],
        json!({"name": "Ada Reader", "email": "ada@example.com"})
    );
    assert_eq!(approval["title"], "spec");
    assert_eq!(
        approval["answers"],
        json!([{"to": 1, "metBy": [ADD_A_BOOK]}]),
        "the answer to Keep a shelf's aim alone: {approval}"
    );
}

#[test]
fn the_main_s_answer_reaches_a_sub_assembly_numbered_by_its_own_aims() {
    let yard = main_planned();
    let (based, sub) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    let git = sub_git(&yard, &sub, &based);
    let (code, started) = start(&yard, &git, (&sub, "share"), &[]);
    assert_eq!(code, Some(0), "{started}");
    let took = &read(&yard, &git, &sub)["yardLog"]["assembly"]["took"];
    assert_eq!(
        took["approval"]["answers"],
        json!([{"to": 1, "metBy": [SHARE_A_LIST]}]),
        "the main's second aim is Share it's first: {took}"
    );
}

#[test]
fn each_criterion_of_a_sub_assembly_s_part_names_the_tasks_of_its_build_that_serve_it_its_requirement_or_its_feature()
 {
    let yard = main_planned();
    let (sub, git) = shipping::sub_started(&yard);
    let by = (&sub, AGENT);
    at_once(&sub);
    written(&yard, &git, by, &viewed("view"), &[]);
    let task = |id: &str, serves: &str, state: &str| {
        json!({"id": id, "kind": "task", "stage": "build", "title": id, "state": state,
               "serves": [serves]})
    };
    let plan = json!([{"id": "plan", "kind": "plan", "stage": "build", "title": "plan",
                       "markdown": "Agreed.", "gate": "plan-approved"},
                      task("itself", ADDED, "open"), task("requirement", RECORDED, "open"),
                      task("feature", ADD_A_BOOK, "open"), task("gone", ADDED, "open")]);
    written(&yard, &git, by, &plan, &["--send"]);
    shipping::approved(&yard, &git, by, "plan");
    let mut dropped = task("gone", ADDED, "dropped");
    dropped["reason"] = json!("Done by the others.");
    written(&yard, &git, by, &json!([dropped]), &[]);
    let took = &read_in(&yard, &git, by)["yardLog"]["assembly"]["took"];
    assert_eq!(
        took["criteria"],
        json!([{"key": ADDED, "tasks": ["itself", "requirement", "feature"]}]),
        "a dropped task builds nothing: {took}"
    );
}

#[test]
fn once_its_part_is_accepted_a_sub_assembly_s_spec_diff_is_its_own_pinned_view_beside_the_main_s_approval()
 {
    let yard = main_planned();
    let (sub, git) = shipping::sub_started(&yard);
    at_once(&sub);
    written(&yard, &git, (&sub, AGENT), &viewed("view"), &[]);
    let given = read_in(&yard, &git, (&sub, AGENT));
    let assembly = &given["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "build", "{assembly}");
    assert_eq!(assembly["specDiff"]["view"], block(&given, "view")["key"]);
    assert_eq!(assembly["specDiff"]["pinned"], true);
    let main = yard.read("s1", &[]);
    assert_eq!(
        assembly["took"]["approval"]["block"],
        block(&main, "spec")["key"]
    );
}

#[test]
fn the_page_server_gives_the_report_of_a_sub_assembly_s_part_holding_its_nodes_alone() {
    let mut yard = main_planned();
    let (sub, git) = shipping::sub_started(&yard);
    yard.git = git;
    let tree = path(&sub);
    let served = Served::start(&yard, &["--tree", &tree]);
    let took = &log_at(&served, &tree, SUB)["yardLog"]["assembly"]["took"];
    let report = &took["report"];
    assert_eq!(keys(&report["graph"]["diff"]), [ADDED], "{took}");
    assert_eq!(keys(&report["status"]["base"]["changed"]), [ADDED]);
    let drawn = keys(&report["graph"]["nodes"]);
    assert!(
        drawn.contains(&ADDED) && drawn.contains(&RECORDED) && drawn.contains(&ADD_A_BOOK),
        "the part's nodes with those above them: {drawn:?}"
    );
    assert!(!drawn.contains(&SHARE_A_LIST), "{drawn:?}");
}

#[test]
fn a_read_without_reports_gives_the_size_of_the_report_of_a_sub_assembly_s_part() {
    let (_, given) = started();
    let took = &given["yardLog"]["assembly"]["took"];
    assert_eq!(took.get("report"), None, "{took}");
    assert!(took["reportBytes"].as_u64().unwrap() > 0, "{took}");
}

#[test]
fn a_read_without_reports_gives_the_counts_of_the_report_of_a_sub_assembly_s_part() {
    let (_, given) = started();
    let took = &given["yardLog"]["assembly"]["took"];
    let counts = took["reportCounts"]
        .as_array()
        .unwrap_or_else(|| panic!("{took}"));
    for list in ["graph.diff", "status.base.changed"] {
        let counted = json!({"list": list, "items": 1});
        assert!(counts.contains(&counted), "{list}: {took}");
    }
}

#[test]
fn qa_s_proof_of_a_sub_assembly_covers_its_part_and_a_criterion_with_no_linked_test_reads_as_not_verified()
 {
    let yard = main_planned();
    let (sub, git) = shipping::sub_started(&yard);
    at_once(&sub);
    written(&yard, &git, (&sub, AGENT), &viewed("view"), &[]);
    proved(&yard, &git, (&sub, AGENT));
    let qa = &read_in(&yard, &git, (&sub, AGENT))["yardLog"]["assembly"]["qa"];
    let criteria = &qa["proof"]["criteria"];
    assert_eq!(keys(criteria), [ADDED], "{qa}");
    assert_eq!(criteria[0]["tests"], json!([]), "{qa}");
    assert_eq!(criteria[0]["passes"], false, "{qa}");
    assert_eq!(qa["proof"]["passes"], false, "{qa}");
}

#[test]
fn qa_s_proof_of_a_sub_assembly_leaves_out_a_criterion_of_its_part_the_base_already_holds() {
    let yard = main_three_ways();
    // Another sub-assembly shipped the change and the removal before this one started.
    let shipped = |scratch: &Scratch| {
        at_once(scratch);
        untitled_gone(scratch, false);
    };
    let (sub, git) = sub_started(&yard, shipped);
    let added = "appears on the shelf at once.\"\n";
    let twice = format!(
        "{added}      - key: {TWICE}\n        name: \"A book added twice appears once.\"\n"
    );
    sub.edit(ADD_A_BOOK_FILE, added, &twice);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    proved(&yard, &git, (&sub, "s1"));
    let qa = &read(&yard, &git, &sub)["yardLog"]["assembly"]["qa"];
    assert_eq!(
        keys(&qa["proof"]["criteria"]),
        [TWICE],
        "the changed criterion the base holds is left out: {qa}"
    );
}
