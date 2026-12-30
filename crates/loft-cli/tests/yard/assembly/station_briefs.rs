//! A station's brief through `loft yard assembly brief`: what the station the Assembly stands at
//! takes from the stations before it, for the cycle it is in, and nothing else of them. Intent
//! takes the Assembly's name, Specify the intent the person agreed, Build the spec diff they
//! approved, QA that spec diff with Build's done tasks and the checks declared, and Ship QA's
//! proof with its checks' last runs; a cycle a return started adds the person's prompt for the
//! stage. A branch with no Assembly at work gives none, and the command writes nothing.

use std::process::Output;

use serde_json::{Value, json};

use super::{
    CHECK, SERVED as CRITERION, aims, answering, approve, assembly, commit, gated, moving, proved,
    specified, started_with,
};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};

/// The Feature file whose criterion the branch changes.
const SHARE: &str = "products/reading-list/sharing/share-a-list.yaml";

/// The name of [`CRITERION`], which [`SHARE`] holds, once the branch changed it.
const CHANGED_NAME: &str = "An edit made through the link is refused, and the link says so.";

/// The intent the person agrees, after a first draft they never saw.
const INTENT: &str = "Readers share one shelf through a link.";

/// The commit that completes Build's task.
const SHARED: &str = "d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";

/// The brief session `s1`'s main agent asks for.
fn brief(yard: &Yard) -> (Output, Value) {
    let output = yard.run(&["assembly", "brief", "--session", "s1"]);
    let briefed = document("assembly-brief", &output);
    (output, briefed)
}

/// The brief at `station`, which it gives.
fn briefed_at(yard: &Yard, station: &str) -> Value {
    let (output, briefed) = brief(yard);
    assert!(output.status.success(), "{briefed}");
    assert_eq!(briefed["outcome"], "briefed", "{briefed}");
    assert_eq!(briefed["station"]["id"], station, "{briefed}");
    briefed
}

/// The text of the brief at `station`.
pub(super) fn text_at(yard: &Yard, station: &str) -> String {
    briefed_at(yard, station)["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The intent `markdown` at Intent, serving intent agreed.
fn intent(markdown: &str) -> String {
    json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "Intent",
            "markdown": markdown, "gate": "intent-agreed", "aims": aims()}])
    .to_string()
}

/// An Assembly started in `yard` whose intent, [`INTENT`], the person agreed after its agent
/// drafted another, its agent at Specify.
fn agreed(yard: Yard) -> Yard {
    let yard = started_with(yard);
    yard.write("s1", &intent("A first draft nobody agreed."), &[]);
    let sent = yard.write("s1", &intent(INTENT), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "intent");
    let moved = yard.write("s1", &moving("order", "specify"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// An Assembly whose spec diff, which changes [`CRITERION`], the person approved, its agent at
/// Build.
pub(super) fn building() -> Yard {
    let yard = agreed(Yard::with_spec());
    yard.scratch.edit(
        SHARE,
        "An edit made through the link is refused.",
        CHANGED_NAME,
    );
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    let moved = yard.write("s1", &moving("specify", "build"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// The task `shelf` at Build in the state `state`.
fn task(state: &str) -> String {
    json!([{"id": "shelf", "kind": "task", "stage": "build", "title": "Share the shelf",
            "state": state, "serves": [CRITERION]}])
    .to_string()
}

/// An Assembly at QA whose Build declared [`CHECK`] and did the task `shelf` in the commit
/// [`SHARED`].
pub(super) fn at_qa() -> Yard {
    let mut yard = building();
    let declared = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
                           "checks": [CHECK]}]);
    yard.write("s1", &declared.to_string(), &[]);
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(&yard, "plan");
    let active = yard.write("s1", &task("active"), &[]);
    assert_eq!(active["outcome"], "written", "{active}");
    commit(
        &mut yard,
        SHARED,
        1_700_000_100,
        "Share the shelf",
        "src/share.rs",
    );
    let done = yard.write("s1", &task("done"), &[]);
    assert_eq!(done["outcome"], "written", "{done}");
    let moved = yard.write("s1", &moving("build", "qa"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// A run of [`CHECK`] at QA that ends with `exit`.
pub(super) fn check(yard: &Yard, exit: &str) {
    super::checks::check(yard, CHECK, exit);
}

/// The test that [`linked`] links to [`CRITERION`].
pub(super) const TEST: &str =
    "#[test]\nfn an_edit_through_the_link_is_refused() {\n    assert!(true);\n}\n";

/// Links [`CRITERION`] to a test and accepts the link, as QA's proof reads it.
pub(super) fn linked(yard: &Yard) {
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

#[test]
fn at_order_the_brief_names_the_assembly_its_station_and_cycle_and_sends_the_agent_to_yard_log() {
    let yard = started_with(Yard::new());
    let briefed = briefed_at(&yard, "order");
    let read = assembly(&yard);
    assert_eq!(briefed["assembly"]["key"], read["key"], "{briefed}");
    assert_eq!(briefed["assembly"]["name"], read["name"]);
    assert_eq!(briefed["cycle"]["key"], read["cycle"]);
    assert_eq!(briefed["cycle"]["number"], 1);
    let text = briefed["text"].as_str().unwrap();
    assert!(text.contains(read["name"].as_str().unwrap()), "{text}");
    assert!(text.contains("Intent"), "{text}");
    assert!(text.contains("working stage"), "{text}");
    assert!(text.contains("earlier stations"), "{text}");
}

#[test]
fn at_specify_the_brief_gives_the_intent_as_the_person_agreed_it() {
    let yard = started_with(Yard::new());
    yard.write("s1", &intent("A first draft nobody agreed."), &[]);
    let mut whole: Value = serde_json::from_str(&intent(INTENT)).unwrap();
    whole[0]["keeps"] = json!(["A shelf has one owner."]);
    whole[0]["leavesOut"] = json!([{"what": "Comments.", "because": "Nobody asked for them."}]);
    yard.write("s1", &whole.to_string(), &["--send"]);
    approve(&yard, "intent");
    yard.write("s1", &moving("order", "specify"), &[]);
    let text = text_at(&yard, "specify");
    assert!(text.contains(INTENT), "{text}");
    for point in [
        "1. A reader keeps a shelf.\n   Because: Readers lose what they mean to read.",
        "What stays:\n\n2. A shelf has one owner.",
        "Left out:\n\n- Comments.\n  Because: Nobody asked for them.",
    ] {
        assert!(text.contains(point), "{point}: {text}");
    }
    assert!(!text.contains("A first draft"), "{text}");
}

#[test]
fn at_build_the_brief_gives_the_approved_spec_diff_as_pinned_in_place_of_the_intent() {
    let yard = building();
    let text = text_at(&yard, "build");
    let pin = &assembly(&yard)["pins"][0];
    assert!(text.contains(pin["stateRoot"].as_str().unwrap()), "{text}");
    if let Some(commit) = pin["commit"].as_str() {
        assert!(text.contains(commit), "{text}");
    }
    let line = (text.lines())
        .find(|line| line.contains(CRITERION))
        .unwrap_or_else(|| panic!("no line names the criterion: {text}"));
    assert!(line.contains("changed"), "{line}");
    assert!(line.contains("criterion"), "{line}");
    assert!(line.contains(CHANGED_NAME), "{line}");
    assert!(!text.contains(INTENT), "{text}");
}

#[test]
fn at_build_and_qa_a_spec_diff_that_changes_nothing_gives_the_approval_naming_what_the_work_builds_on()
 {
    let yard = agreed(Yard::with_spec());
    let answer = |because: &str| {
        let mut answer = answering("spec");
        answer["title"] = json!("Spec held already");
        answer["answers"] = json!([{"to": 1, "metBy": [CRITERION], "because": because}]);
        answer
    };
    let drafted = json!([
        {"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"},
        answer("A first draft nobody approved.")
    ]);
    yard.write("s1", &drafted.to_string(), &[]);
    let held = "The specification holds the intent already.";
    let approved = json!([answer(held)]);
    let sent = yard.write("s1", &approved.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    yard.write("s1", &moving("specify", "build"), &[]);
    let at_build = text_at(&yard, "build");
    yard.write("s1", &gated("plan", "build", "plan-approved"), &["--send"]);
    approve(&yard, "plan");
    yard.write("s1", &moving("build", "qa"), &[]);
    for text in [at_build, text_at(&yard, "qa")] {
        let sentence = "It changes nothing: the work builds on the specification as it stands,";
        assert!(text.contains(sentence), "{text}");
        assert!(text.contains("### Spec held already"), "{text}");
        assert!(text.contains("1. A reader keeps a shelf."), "{text}");
        let met = (text.lines()).find(|line| line.contains(CRITERION));
        assert!(
            met.is_some_and(|line| line.contains("criterion AC-")),
            "{text}"
        );
        assert!(text.contains(held), "{text}");
        assert!(!text.contains("A first draft nobody approved."), "{text}");
    }
}

#[test]
fn a_spec_diff_that_changes_something_gives_no_approval_text_in_the_brief() {
    let yard = building();
    let text = text_at(&yard, "build");
    assert!(!text.contains("It changes nothing"), "{text}");
    assert!(!text.contains("### spec"), "{text}");
}

#[test]
fn at_qa_the_brief_gives_the_spec_diff_build_s_done_tasks_with_their_commits_and_the_checks() {
    let yard = at_qa();
    let text = text_at(&yard, "qa");
    assert!(text.contains(CRITERION), "{text}");
    let task = (text.lines())
        .find(|line| line.contains("Share the shelf"))
        .unwrap_or_else(|| panic!("no line names the task: {text}"));
    assert!(task.contains(SHARED), "{task}");
    assert!(text.contains(CHECK), "{text}");
    assert!(!text.contains(INTENT), "{text}");
}

#[test]
fn at_ship_the_brief_gives_qa_s_proof_and_the_last_run_of_each_check_with_its_exit_code() {
    let yard = at_qa();
    let declared = json!([{"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                           "checks": [CHECK]}]);
    yard.write("s1", &declared.to_string(), &[]);
    linked(&yard);
    check(&yard, "1");
    check(&yard, "0");
    proved(&yard, "proof");
    let request = gated("ship-request", "ship", "ship-approved");
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "ship-request");
    let moved = yard.write("s1", &moving("qa", "ship"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    let text = text_at(&yard, "ship");
    let proved = (text.lines())
        .find(|line| line.contains(CRITERION))
        .unwrap_or_else(|| panic!("no line names the criterion: {text}"));
    assert!(proved.contains("passes"), "{proved}");
    assert!(!proved.contains("does not pass"), "{proved}");
    let run = (text.lines())
        .find(|line| line.contains(CHECK))
        .unwrap_or_else(|| panic!("no line names the check: {text}"));
    assert!(run.contains("exit 0"), "{run}");
    assert!(!text.contains("Share the shelf"), "{text}");
}

#[test]
fn a_cycle_a_return_started_names_where_it_came_from_and_gives_the_reason_as_the_prompt() {
    let yard = building();
    let reason = "Split the sharing Feature in two.";
    let back = [
        "assembly",
        "back",
        "--session",
        "s1",
        "--to",
        "specify",
        "--reason",
        reason,
    ];
    let returned = document("assembly-back", &yard.run(&back));
    assert_eq!(returned["outcome"], "returned", "{returned}");
    let briefed = briefed_at(&yard, "specify");
    assert_eq!(briefed["cycle"]["number"], 2, "{briefed}");
    assert_eq!(briefed["returned"]["from"]["id"], "build", "{briefed}");
    assert_eq!(briefed["returned"]["reason"], reason);
    let text = briefed["text"].as_str().unwrap();
    assert!(text.contains("Build"), "{text}");
    assert!(text.contains(reason), "{text}");
    assert!(text.contains(INTENT), "{text}");
}

/// Raises the issues `sag` and `wobble` at QA and answers them together, with the stations
/// `picks` names in that order.
fn answered(picks: [&str; 2]) -> Yard {
    let yard = at_qa();
    let issues = json!([{"id": "sag", "kind": "question", "stage": "qa",
                         "prompt": "The shelf sags under ten books.", "header": "Sag",
                         "issue": {"review": "The shelf sags."}},
                        {"id": "wobble", "kind": "question", "stage": "qa",
                         "prompt": "The legs wobble.", "header": "Wobble",
                         "issue": {"review": "The legs wobble on tiles."}}]);
    let raised = yard.write("s1", &issues.to_string(), &["--send"]);
    assert_eq!(raised["outcome"], "written", "{raised}");
    let answers = json!([{"block": "sag", "labels": [picks[0]]},
                         {"block": "wobble", "labels": [picks[1]]}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    yard
}

#[test]
fn a_cycle_a_return_of_issues_started_gives_each_issue_by_its_id_and_what_it_stands_on() {
    let yard = answered(["Build", "Build"]);
    let briefed = briefed_at(&yard, "build");
    let carried = briefed["returned"]["issues"].as_array().unwrap();
    let ids: Vec<&Value> = carried.iter().map(|issue| &issue["id"]).collect();
    assert_eq!(ids, ["sag", "wobble"], "{briefed}");
    assert_eq!(
        carried[1]["standsOn"],
        json!({"review": "The legs wobble on tiles."})
    );
    let text = briefed["text"].as_str().unwrap();
    for each in [
        "The shelf sags under ten books.",
        "`sag`",
        "The shelf sags.",
        "The legs wobble.",
        "`wobble`",
        "The legs wobble on tiles.",
        "`closes`",
    ] {
        assert!(text.contains(each), "{each}: {text}");
    }
}

#[test]
fn an_open_issue_answered_with_a_station_reaches_its_brief_though_the_return_went_earlier() {
    let yard = answered(["Build", "Specify"]);
    let at_specify = briefed_at(&yard, "specify");
    assert_eq!(
        at_specify["returned"]["issues"].as_array().unwrap().len(),
        2
    );
    assert!(at_specify.get("issues").is_none(), "{at_specify}");
    specified_again(&yard);
    let briefed = briefed_at(&yard, "build");
    assert!(briefed.get("returned").is_none(), "{briefed}");
    let left = briefed["issues"].as_array().unwrap();
    let ids: Vec<&Value> = left.iter().map(|issue| &issue["id"]).collect();
    assert_eq!(ids, ["sag"], "{briefed}");
    assert_eq!(left[0]["standsOn"], json!({"review": "The shelf sags."}));
    let text = briefed["text"].as_str().unwrap();
    for each in ["`sag`", "The shelf sags.", "`closes`"] {
        assert!(text.contains(each), "{each}: {text}");
    }
    assert!(!text.contains("`wobble`"), "{text}");
}

/// Specify's view of a later state and its approval, sent again and approved, which moves the
/// Assembly sent back to Specify on to Build.
fn specified_again(yard: &Yard) {
    // A view of a later state goes right after the first, before the approval, which keeps its
    // place.
    let again = json!([
        {"id": "view-again", "kind": "loft", "stage": "specify", "view": "spec-change",
         "after": "view"},
        answering("spec")
    ]);
    let sent = yard.write("s1", &again.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(yard, "spec");
}

#[test]
fn a_rejection_naming_build_that_went_back_first_to_specify_reaches_build_s_next_brief_alone() {
    let yard = at_qa();
    let asked = json!([{"id": "summary", "kind": "approval", "stage": "qa", "title": "Summary",
                        "markdown": "Every check passes."},
                       {"id": "sag", "kind": "question", "stage": "qa",
                        "prompt": "The shelf sags under ten books.", "header": "Sag",
                        "issue": {"review": "The shelf sags."}}]);
    let sent = yard.write("s1", &asked.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let answers = json!([{"block": "summary", "verdict": "rejected",
                          "reason": "Redo the importer.", "station": "build"},
                         {"block": "sag", "labels": ["Specify"]}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let at_specify = briefed_at(&yard, "specify");
    assert!(at_specify.get("rejections").is_none(), "{at_specify}");
    specified_again(&yard);
    let briefed = briefed_at(&yard, "build");
    let rejections = briefed["rejections"].as_array().unwrap();
    assert_eq!(rejections.len(), 1, "{briefed}");
    assert_eq!(rejections[0]["id"], "summary");
    assert_eq!(rejections[0]["reason"], "Redo the importer.");
    let text = briefed["text"].as_str().unwrap();
    for each in ["`summary`", "Redo the importer."] {
        assert!(text.contains(each), "{each}: {text}");
    }
    yard.write(
        "s1",
        &gated("plan-again", "build", "plan-approved"),
        &["--send"],
    );
    approve(&yard, "plan-again");
    let moved = yard.write("s1", &moving("build", "qa"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    let back = ["assembly", "back", "--session", "s1", "--to", "build"];
    let returned = document(
        "assembly-back",
        &yard.run(&[&back[..], &["--reason", "Again."]].concat()),
    );
    assert_eq!(returned["outcome"], "returned", "{returned}");
    let later = briefed_at(&yard, "build");
    assert!(later.get("rejections").is_none(), "{later}");
    assert!(
        !later["text"]
            .as_str()
            .unwrap()
            .contains("Redo the importer."),
        "{later}"
    );
}

#[test]
fn a_branch_with_no_assembly_at_work_gives_no_brief_and_exits_0() {
    let none = |yard: &Yard| {
        let (output, briefed) = brief(yard);
        assert_eq!(output.status.code(), Some(0), "{briefed}");
        assert_eq!(briefed["outcome"], "none", "{briefed}");
        assert!(briefed.get("text").is_none(), "{briefed}");
    };
    let yard = Yard::new();
    none(&yard);
    let plain = json!([{"id": "work", "kind": "stage", "title": "Work", "status": "active"}]);
    yard.write("s1", &plain.to_string(), &[]);
    none(&yard);
    let dropped = started_with(Yard::new());
    let drop = ["close", "--session", "s1", "--drop", "No longer wanted."];
    let closed = document("close", &dropped.run(&drop));
    assert_eq!(closed["outcome"], "dropped", "{closed}");
    none(&dropped);
}

#[test]
fn the_brief_says_whether_the_session_that_asks_recorded_anything_before_the_cycle_began() {
    let worked = |yard: &Yard, session: &str| {
        let asked = yard.run(&["assembly", "brief", "--session", session]);
        let briefed = document("assembly-brief", &asked);
        assert_eq!(briefed["outcome"], "briefed", "{briefed}");
        briefed["workedEarlier"].clone()
    };
    // Starting the Assembly is the act that starts its first cycle, so nothing comes before it.
    let at_order = started_with(Yard::new());
    assert_eq!(worked(&at_order, "s1"), json!(false));
    let at_specify = agreed(Yard::new());
    assert_eq!(worked(&at_specify, "s1"), json!(true));
    assert_eq!(worked(&at_specify, "s2"), json!(false));
}

#[test]
fn asking_for_a_brief_writes_nothing() {
    let yard = building();
    let before = snapshot(&yard.scratch.0);
    briefed_at(&yard, "build");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}
